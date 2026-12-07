use std::{collections::HashMap, future::pending, sync::Arc, time::Duration};

use chrono::Utc;
use poise::serenity_prelude::{ChannelId, MessageId};
use reqwest::Url;
use sqlx::{Pool, Sqlite};
use tokio::{
    sync::{Notify, RwLock},
    time::sleep,
};
use tracing::error;

use crate::discord::{
    HandledError,
    administration::{
        replays::{
            config::ReplayConfig,
            data::{SessionStatus, TrackedSession, format_replay_label, get_replay_id_from_label},
            replay_api::Replay,
        },
        vast_api::{
            Vast,
            endpoints::{
                instances::{InstanceCreateRequest, VastInstanceListResponse},
                search::{
                    BundleSearchFilterOperator::{Eq, Gte, Lte},
                    BundleSearchOrder,
                    BundleSearchOrderDirection::Asc,
                    BundleSearchRequest, BundleSearchResponseOffer, InstanceKind,
                },
            },
            regions::{RegionType, get_regions},
        },
    },
};

#[derive(Default)]
pub struct ChangedSessions {
    // Instance IDs on Vast's API that need to be removed
    pub to_remove: Vec<i64>,
    pub ended: Vec<TrackedSession>,
    // Replay IDs to be used via the sessions hashmap
    pub updated: Vec<i64>,
}

#[derive(Clone)]
pub struct ReplayManager {
    db: Pool<Sqlite>,
    pub config: ReplayConfig,
    sessions: Arc<RwLock<HashMap<i64, TrackedSession>>>,
    notifier: Arc<Notify>,
}

pub mod messages;

fn parse_nvidia_driver_version(version: &String) -> Option<(u32, u32, u32)> {
    let mut parts = version.split('.').map(|s| s.parse::<u32>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

fn get_lowest_ram(replay_size: u64) -> u64 {
    let size_mb = replay_size / 1_000_000;
    match size_mb {
        ..600 => 31000,
        600..800 => 46000,
        800.. => 62000,
    }
}

// TODO: Calculate ram size based on replay_size
fn get_cheapest_offer_search(replay_size: u64, region: RegionType) -> BundleSearchRequest {
    BundleSearchRequest {
        kind: Some(InstanceKind::OnDemand),
        verified: Some(Eq(true.into())),
        rentable: Some(Eq(true.into())),
        gpu_arch: Some(Eq("nvidia".into())),
        num_gpus: Some(Gte(1.into())),
        cpu_ram: Some(Gte(get_lowest_ram(replay_size).into())),
        reliability: Some(Gte(0.95.into())),
        inet_down: Some(Gte(100.into())),
        inet_up: Some(Gte(100.into())),
        direct_port_count: Some(Gte(1.into())),
        order: Some(vec![BundleSearchOrder("dph_total".into(), Asc)]),
        geolocation: get_regions(region),
        // Performance standards
        pci_gen: Some(Gte(4.into())),
        disk_bw: Some(Gte(500.into())),
        cpu_ghz: Some(Gte(2.2.into())),
        cpu_cores_effective: Some(Gte(4.into())),
        // Cost
        inet_down_cost: Some(Lte(0.02.into())),
        inet_up_cost: Some(Lte(0.02.into())),
        ..Default::default()
    }
}

fn get_instance_creation_request(
    image: String,
    label: String,
    replay_url: Url,
    password: String,
) -> InstanceCreateRequest {
    InstanceCreateRequest {
        image: image,
        label: Some(label),
        env: Some(HashMap::from([
            ("REPLAY".into(), replay_url.to_string()),
            ("PASSWD".into(), password),
            ("-p 8080:8080".into(), "1".into()),
        ])),
        cancel_unavail: Some(true),
        runtype: Some("args".into()),
        args_str: Some("".into()),
        client_id: Some("me".into()),
        disk: Some(8.0),
        ..Default::default()
    }
}

fn generate_random_password() -> String {
    std::iter::repeat_with(fastrand::alphanumeric)
        .take(10)
        .collect()
}

impl ReplayManager {
    pub async fn from_db(db: Pool<Sqlite>) -> Self {
        let config = ReplayConfig::from_db(db.clone()).await.unwrap_or_else(|e| {
            error!("Failed to load replays config from database: {e}");
            ReplayConfig::empty(db.clone())
        });

        Self {
            db,
            config,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            notifier: Arc::new(Notify::new()),
        }
    }

    pub async fn get_replay(&self, replay_id: i64) -> Result<Option<Replay>, HandledError> {
        let replays = self
            .config
            .get_replays()
            .await
            .ok_or_else(|| {
                HandledError::UserfacingError("Replay API URL has not been configured.".into())
            })?
            .get_replays()
            .await
            .map_err(|e| {
                error!("Failed to fetch replay list from the Replay API: {e}");
                HandledError::UserfacingError(
                    "Failed to fetch replay list from the Replay API.".into(),
                )
            })?;
        Ok(replays.into_iter().find(|r| r.replay_id == replay_id))
    }

    pub async fn get_replay_session(&self, replay_id: i64) -> Option<TrackedSession> {
        self.sessions.read().await.get(&replay_id).cloned()
    }

    pub async fn start_instance(
        &self,
        replay: &Replay,
        status_message: Option<(ChannelId, MessageId)>,
        region: RegionType,
    ) -> Result<TrackedSession, HandledError> {
        let vast = self.config.get_vast().await.ok_or_else(|| {
            HandledError::UserfacingError("Vast.ai has not been configured.".into())
        })?;

        let config = self.config.get_settings().await;
        let Some(max_cost_usd) = config.max_cost_usd else {
            return Err(HandledError::UserfacingError(
                "Max cost has not been configured.".into(),
            ));
        };
        let Some(docker_image) = config.docker_image else {
            return Err(HandledError::UserfacingError(
                "Docker image has not been configured.".into(),
            ));
        };
        let Some(default_ttl_minutes) = config.default_ttl_minutes else {
            return Err(HandledError::UserfacingError(
                "Default TTL has not been configured.".into(),
            ));
        };

        let mut sessions = self.sessions.write().await;
        if sessions.contains_key(&replay.replay_id) {
            return Err(HandledError::UserfacingError(format!(
                "A session for replay ID {} is already active.",
                replay.replay_id
            )));
        }

        let offer = self
            .find_cheapest_offer(&vast, max_cost_usd, replay.replay_size_bytes, region)
            .await?
            .ok_or_else(|| {
                HandledError::UserfacingError("No suitable offer found on Vast.ai.".into())
            })?;

        let password = generate_random_password();

        let instance = vast
            .create_instance(
                offer.id,
                get_instance_creation_request(
                    docker_image.clone(),
                    format_replay_label(replay.replay_id),
                    replay.replay_url.clone(),
                    password.clone(),
                ),
            )
            .await
            .map_err(|e| {
                error!("Failed to create instance on Vast.ai: {e}");
                HandledError::UserfacingError("Failed to create instance on Vast.ai.".into())
            })?;
        if !instance.success {
            error!("Failed to create instance on Vast.ai: {:?}", instance);
            return Err(HandledError::UserfacingError(
                "Failed to create instance on Vast.ai.".into(),
            ));
        }

        let session = TrackedSession {
            replay: replay.clone(),
            instance_id: instance.new_contract,
            started_at: Utc::now(),
            expires_at: Utc::now() + chrono::Duration::minutes(default_ttl_minutes),
            status: SessionStatus::Provisioning {
                status_message: None,
            },
            status_message,
            password,
        };
        sessions.insert(replay.replay_id, session.clone());
        self.notifier.notify_one();

        Ok(session)
    }

    pub async fn find_cheapest_offer(
        &self,
        vast: &Vast,
        max_cost: f64,
        replay_size: u64,
        region: RegionType,
    ) -> Result<Option<BundleSearchResponseOffer>, HandledError> {
        let request = get_cheapest_offer_search(replay_size, region);

        let response = vast.search_bundles(request).await.map_err(|e| {
            error!("Failed to search for bundles on Vast.ai: {e}");
            HandledError::UserfacingError("Failed to search for instance on Vast.ai.".into())
        })?;

        let mut offers = response.offers;
        // Selkies requires NVIDIA driver 595.80.xx or higher to work properly
        offers.retain(|x| {
            let version = parse_nvidia_driver_version(&x.driver_version);
            match version {
                Some(v) => v >= (595, 80, 0),
                None => false,
            }
        });
        offers.sort_by(|a, b| a.dph_total.total_cmp(&b.dph_total));

        if offers.is_empty() || offers[0].dph_total > max_cost {
            Ok(None)
        } else {
            Ok(Some(offers[0].clone()))
        }
    }

    pub async fn stop_session(&self, replay_id: i64) -> Result<(), HandledError> {
        {
            let mut sessions = self.sessions.write().await;
            let session = sessions.get_mut(&replay_id).ok_or_else(|| {
                HandledError::UserfacingError(format!(
                    "No active session found for replay ID {replay_id}."
                ))
            })?;
            session.expires_at = chrono::DateTime::UNIX_EPOCH;
        }

        self.notifier.notify_one();
        Ok(())
    }

    pub async fn extend_session(
        &self,
        replay_id: i64,
        minutes: i64,
    ) -> Result<TrackedSession, HandledError> {
        let mut sessions = self.sessions.write().await;
        let session = sessions.get_mut(&replay_id).ok_or_else(|| {
            HandledError::UserfacingError(format!(
                "No active session found for replay ID {replay_id}."
            ))
        })?;
        session.expires_at = Utc::now() + chrono::Duration::minutes(minutes);

        self.notifier.notify_one();
        Ok(session.clone())
    }

    pub async fn run_supervisor(self, ctx: poise::serenity_prelude::Context) {
        loop {
            let had_error = self.tick_loop(&ctx).await;

            let next_wakeup = if had_error {
                // We need to retry after an error to avoid sessions getting stuck as active
                Some(Duration::from_secs(30))
            } else {
                self.next_wakeup().await
            };

            tokio::select! {
                _ = async {
                    match next_wakeup {
                        // Wait however long we need to wait
                        Some(next) => sleep(next).await,
                        // Wait forever
                        None => pending::<()>().await,
                    }
                } => {
                }
                _ = self.notifier.notified() => {
                    // Notifier notified
                }
            }
        }
    }

    pub async fn next_wakeup(&self) -> Option<Duration> {
        // Unconfigured == wait forever
        if self.config.get_vast().await.is_none() {
            return None;
        }

        let sessions = self.sessions.read().await;

        let now = Utc::now();
        let mut wakeup: Option<Duration> = None;

        // Wake up the next time a session is due to expire
        if let Some(next_expire) = sessions.values().map(|s| s.expires_at).min() {
            wakeup = Some(
                (next_expire - now)
                    .to_std()
                    .unwrap_or(Duration::from_secs(10)),
            );
        }

        // Check if any session is currently provisioning. If yes, wake up every 10 seconds for better UX.
        if sessions
            .values()
            .any(|s| matches!(&s.status, SessionStatus::Provisioning { .. }))
        {
            wakeup = wakeup.map(|w| w.min(Duration::from_secs(10)));
        }

        wakeup
    }

    // One tick of the supervisor
    // Returns true if there was an error
    async fn tick_loop(&self, ctx: &poise::serenity_prelude::Context) -> bool {
        let vast = match self.config.get_vast().await {
            Some(v) => v,
            // Not an error, just unconfigured
            None => return false,
        };

        let instances = match vast.list_instances().await {
            Ok(i) => i,
            Err(e) => {
                error!("Failed to list instances from Vast.ai: {e}");
                return true;
            }
        };

        let mut had_error = false;
        let mut changes = ChangedSessions::default();

        // Lock is only held for a very short time
        {
            let mut sessions = self.sessions.write().await;
            // Expire sessoins that we either know nothing about or have hit their expiry time
            Self::expire_sessions(&mut sessions, &instances, &mut changes);
            // Pull in information from Vast.ai's api to update the session details for use in the discord messages
            Self::update_sessions(&mut sessions, &instances, &mut changes);
        };

        // Call DELETE on all expired sessions
        for id in &changes.to_remove {
            if let Err(e) = vast.delete_instance(*id).await {
                error!("Failed to delete expired instance {id} from Vast.ai: {e}");
                had_error = true;
            }
        }

        self.update_status_messages(ctx.clone(), changes).await;

        had_error
    }

    // Remove all sessions that have expired and return the respective IDs
    fn expire_sessions(
        sessions: &mut HashMap<i64, TrackedSession>,
        instances: &VastInstanceListResponse,
        changes: &mut ChangedSessions,
    ) {
        let now = Utc::now();

        // First, remove all instances that are not currently being tracked by this bot
        for instance in &instances.instances {
            let Some(label) = instance.label.as_deref() else {
                continue;
            };
            let Some(replay_id) = get_replay_id_from_label(label) else {
                continue;
            };

            let is_stopped = matches!(
                instance.actual_status.as_deref(),
                Some("stopped") | Some("exited")
            );

            if !sessions.contains_key(&replay_id) || is_stopped {
                changes.to_remove.push(instance.id);
                if let Some(session) = sessions.remove(&replay_id) {
                    // Needs to be pushed here so the bot can update the discord message
                    changes.ended.push(session);
                }
            }
        }

        // Then, remove all expired sessions
        // Using filter + remove allows us to move the memory instead of cloning. Microoptimizations yay!
        let expired_keys: Vec<i64> = sessions
            .iter()
            .filter(|(_, s)| s.expires_at <= now)
            .map(|(&replay_id, _)| replay_id)
            .collect();

        for replay_id in expired_keys {
            if let Some(mut session) = sessions.remove(&replay_id) {
                session.status = SessionStatus::Ended;
                changes.to_remove.push(session.instance_id);
                changes.ended.push(session);
            }
        }
    }

    // Update the sessions based on information from Vast.ai's API.
    fn update_sessions(
        sessions: &mut HashMap<i64, TrackedSession>,
        instances: &VastInstanceListResponse,
        changes: &mut ChangedSessions,
    ) {
        // Loop over instances instead of sessions because a hashmap lookup is faster
        for instance in &instances.instances {
            let Some(label) = instance.label.as_deref() else {
                continue;
            };
            let Some(replay_id) = get_replay_id_from_label(label) else {
                continue;
            };

            let Some(session) = sessions.get_mut(&replay_id) else {
                continue;
            };

            let mut changed: bool = false;

            // If marked as provisioning but actually running, update the session to running
            if let SessionStatus::Provisioning { status_message } = &mut session.status {
                if matches!(instance.actual_status.as_deref(), Some("running")) {
                    if let Some(url) = instance.get_url() {
                        session.status = SessionStatus::Running { url };
                        changed = true;
                    }
                } else {
                    // Update the status message only if it changes
                    if status_message != &instance.status_msg {
                        *status_message = instance.status_msg.clone();
                        changed = true;
                    }
                }
            }

            if changed {
                changes.updated.push(replay_id);
            }
        }
    }
}
