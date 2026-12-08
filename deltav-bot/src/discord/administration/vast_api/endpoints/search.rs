use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_with::skip_serializing_none;

use crate::discord::administration::vast_api::{
    Vast,
    VastError::{self, InvalidResponse, ReqwestError},
    endpoints::errors::handle_error_response,
};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BundleSearchResponse {
    pub offers: Vec<BundleSearchResponseOffer>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
// More poorly documented so implementing subset and using f64 in most places
pub struct BundleSearchResponseOffer {
    pub id: i64,
    pub ask_contract_id: i64,
    pub bundle_id: i64,
    pub cpu_cores: f64,
    pub cpu_cores_effective: f64,
    pub cpu_arch: String,
    pub cpu_name: String,
    pub cpu_ram: f64,
    pub cpu_ghz: f64,
    pub disk_space: f64,
    pub dph_base: f64,
    pub dph_total: f64,
    pub driver_version: String,
    pub gpu_arch: String,
    pub gpu_name: String,
    pub gpu_ram: f64,
    pub gpu_total_ram: f64,
    pub reliability: f64,
    pub total_flops: f64,
    pub num_gpus: f64,
    pub instance: BundleSearchResponseOfferInstance,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BundleSearchResponseOfferInstance {
    pub gpu_cost_per_hour: f64,
    pub disk_hour: f64,
    pub total_hour: f64,
    pub discount_total_hour: f64,
    pub discounted_total_per_hour: f64,
}

// GET /api/v0/bundles
// TODO: builder mayhaps
#[skip_serializing_none]
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BundleSearchRequest {
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<InstanceKind>,
    /// Whether machine is verified.
    pub verified: Option<BundleSearchFilterOperator>,
    /// Whether machine is rentable.
    pub rentable: Option<BundleSearchFilterOperator>,
    /// When set to true, include offers where the calling user already has rented GPUs.
    /// This is useful for finding offers on machines you're already renting.
    pub rented: Option<BundleSearchFilterOperator>,
    /// GPU model name.
    pub gpu_name: Option<BundleSearchFilterOperator>,
    /// Machine reliability score (0-1)
    pub reliability: Option<BundleSearchFilterOperator>,
    /// Number of GPUs.
    pub num_gpus: Option<BundleSearchFilterOperator>,
    /// GPU RAM in MB.
    pub gpu_ram: Option<BundleSearchFilterOperator>,
    /// Minimum required rental duration in seconds (the offer must be available for at least this long from now).
    pub duration: Option<BundleSearchFilterOperator>,
    /// Filter by specific host machine ID.
    pub machine_id: Option<BundleSearchFilterOperator>,
    /// DLPerf per dollar per hour.
    pub dlperf_per_dphtotal: Option<BundleSearchFilterOperator>,
    /// Total $/hour rental cost.
    pub dphtotal: Option<BundleSearchFilterOperator>,
    /// TFLOPs per $/hour
    pub flops_per_dphtotal: Option<BundleSearchFilterOperator>,
    /// Machine location (two letter country code).
    pub geolocation: Option<BundleSearchFilterOperator>,
    /// Host machine GPU architecture (e.g. nvidia, amd).
    pub gpu_arch: Option<BundleSearchFilterOperator>,
    /// Deep Learning performance score.
    pub dlperf: Option<BundleSearchFilterOperator>,
    /// Maximum supported CUDA version.
    pub cuda_max_good: Option<BundleSearchFilterOperator>,
    /// Download bandwidth in MB/s.
    pub inet_down: Option<BundleSearchFilterOperator>,
    /// Upload bandwidth in MB/s.
    pub inet_up: Option<BundleSearchFilterOperator>,
    /// Download bandwidth cost in dollars per GB.
    pub inet_down_cost: Option<BundleSearchFilterOperator>,
    /// Upload bandwidth cost in dollars per GB.
    pub inet_up_cost: Option<BundleSearchFilterOperator>,
    /// NVIDIA driver version.
    pub driver_version: Option<BundleSearchFilterOperator>,
    /// CUDA compute capability multiplied by 100.
    pub compute_cap: Option<BundleSearchFilterOperator>,
    /// Host machine CPU architecture.
    pub cpu_arch: Option<BundleSearchFilterOperator>,
    /// Whether the CPU supports the AVX instruction set.
    pub has_avx: Option<BundleSearchFilterOperator>,
    /// Number of virtual CPUs.
    pub cpu_cores: Option<BundleSearchFilterOperator>,
    /// Effective virtual CPU count for the offer.
    pub cpu_cores_effective: Option<BundleSearchFilterOperator>,
    /// CPU clock speed in GHz.
    pub cpu_ghz: Option<BundleSearchFilterOperator>,
    /// CPU RAM in MB.
    pub cpu_ram: Option<BundleSearchFilterOperator>,
    /// Whether to show only datacenter offers.
    pub datacenter: Option<BundleSearchFilterOperator>,
    /// Whether to include external offers.
    pub external: Option<BundleSearchFilterOperator>,
    /// Disk read bandwidth in MB/s.
    pub disk_bw: Option<BundleSearchFilterOperator>,
    /// Disk storage space in GB.
    pub disk_space: Option<BundleSearchFilterOperator>,
    /// NVLink interconnect bandwidth in GB/s.
    pub bw_nvlink: Option<BundleSearchFilterOperator>,
    /// GPU power limit in watts.
    pub gpu_max_power: Option<BundleSearchFilterOperator>,
    /// GPU temperature limit in Celsius.
    pub gpu_max_temp: Option<BundleSearchFilterOperator>,
    /// GPU memory bandwidth in GB/s.
    pub gpu_mem_bw: Option<BundleSearchFilterOperator>,
    /// Total GPU RAM across all GPUs in MB.
    pub gpu_total_ram: Option<BundleSearchFilterOperator>,
    /// Fraction of total GPU resources offered.
    pub gpu_frac: Option<BundleSearchFilterOperator>,
    /// Whether the GPU has an attached display.
    pub gpu_display_active: Option<BundleSearchFilterOperator>,
    /// Number of direct ports.
    pub direct_port_count: Option<BundleSearchFilterOperator>,
    /// Host user ID.
    pub host_id: Option<BundleSearchFilterOperator>,
    /// Offer ID.
    pub id: Option<BundleSearchFilterOperator>,
    /// Minimum bid price in dollars per hour.
    pub min_bid: Option<BundleSearchFilterOperator>,
    /// Motherboard name.
    pub mobo_name: Option<BundleSearchFilterOperator>,
    /// PCIe generation.
    pub pci_gen: Option<BundleSearchFilterOperator>,
    /// PCIe bandwidth between the CPU and GPU.
    pub pcie_bw: Option<BundleSearchFilterOperator>,
    /// Storage cost in dollars per GB per month.
    pub storage_cost: Option<BundleSearchFilterOperator>,
    /// Whether the IP address is static or stable.
    pub static_ip: Option<BundleSearchFilterOperator>,
    /// Total theoretical GPU compute performance across all GPUs in TFLOPs.
    pub total_flops: Option<BundleSearchFilterOperator>,
    /// Host machine Ubuntu OS version.
    pub os_version: Option<BundleSearchFilterOperator>,
    /// Host machine Ubuntu OS version.
    pub ubuntu_version: Option<BundleSearchFilterOperator>,
    /// Machine verification status.
    pub verification: Option<BundleSearchFilterOperator>,
    /// Whether the machine is a VM instance.
    pub vms_enabled: Option<BundleSearchFilterOperator>,
    /// Sort fields and directions.
    pub order: Option<Vec<BundleSearchOrder>>,
    /// Storage allocation size in GB. Defaults to 8 GB and cannot be changed after instance creation.
    pub allocated_storage: Option<f64>,
}

#[derive(Serialize, Deserialize, Copy, Clone, Debug)]
#[serde(rename_all = "lowercase")]
pub enum InstanceKind {
    OnDemand,
    Interruptible,
    Reserved,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "lowercase")]
pub enum BundleSearchFilterOperator {
    Eq(Value),
    Neq(Value),
    Gt(Value),
    Lt(Value),
    Gte(Value),
    Lte(Value),
    In(Vec<Value>),
    NotIn(Vec<Value>),
}

#[derive(Serialize, Deserialize, Copy, Clone, Debug)]
#[serde(rename_all = "lowercase")]
pub enum BundleSearchOrderDirection {
    Asc,
    Desc,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
/// (field name, sort direction)
pub struct BundleSearchOrder(pub String, pub BundleSearchOrderDirection);

mod tests {
    #[allow(unused)]
    use super::{BundleSearchFilterOperator::*, BundleSearchOrderDirection::*, *};

    #[test]
    pub fn basic_request_ser() {
        let request = BundleSearchRequest {
            geolocation: Some(In(vec!["US".into()].into())),
            cpu_ram: Some(Gte(65536.into())),
            allocated_storage: Some(8.0),
            order: Some(vec![BundleSearchOrder("dphtotal".into(), Asc)]),
            ..Default::default()
        };
        let expected_value = r#"{"geolocation":{"in":["US"]},"cpu_ram":{"gte":65536},"order":[["dphtotal","asc"]],"allocated_storage":8.0}"#;
        assert_eq!(expected_value, serde_json::to_string(&request).unwrap())
    }
}

impl Vast {
    /// GET /api/v0/bundles
    pub async fn search_bundles(
        &self,
        request: BundleSearchRequest,
    ) -> Result<BundleSearchResponse, VastError> {
        let api_url = format!("{}/v0/bundles", self.api_url);

        let resp = self
            .http
            .post(&api_url)
            .json::<BundleSearchRequest>(&request)
            .send()
            .await
            .map_err(|e| ReqwestError(e))?;

        let resp_status = resp.status();
        let resp_str = resp.text().await.map_err(|e| ReqwestError(e))?;

        if let Some(e) = handle_error_response(&api_url, resp_status, &resp_str).await? {
            return Err(VastError::EndpointError(resp_status.as_u16(), e));
        }

        match serde_json::from_str::<BundleSearchResponse>(&resp_str) {
            Ok(x) => {
                return Ok(x);
            }
            Err(e) => {
                return Err(InvalidResponse(api_url, e.to_string()));
            }
        };
    }
}
