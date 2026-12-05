use std::sync::LazyLock;

use poise::serenity_prelude::CreateSelectMenuOption;
use serde_json::Value;
use strum::{Display, EnumIter, FromRepr, IntoEnumIterator};

use crate::discord::administration::vast_api::endpoints::search::BundleSearchFilterOperator::{
    self, In,
};

#[derive(Debug, FromRepr, EnumIter, Display)]
#[repr(u8)]
pub enum RegionType {
    NorthAmerica = 1,
    Europe,
    SouthAmerica,
    Oceania,
    Africa,
    Asia,
    Any = 0,
}

impl RegionType {
    pub fn select_menu_options() -> Vec<CreateSelectMenuOption> {
        Self::iter()
            .map(|x| CreateSelectMenuOption::new(x.to_string(), (x as u8).to_string()))
            .collect()
    }
}

static NA_REGIONS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    vec![
        "US", "CA", "MX", "GT", "HN", "BZ", "CR", "PA", "CU", "JM", "HT", "DO", "PR", "BS", "AG",
        "DM", "GD", "KN", "LC", "VC", "TT", "BB",
    ]
    .into_iter()
    .map(|x| x.into())
    .collect()
});

static SA_REGIONS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    vec![
        "BR", "AR", "CL", "BO", "CO", "EC", "GY", "PY", "PE", "SR", "UY", "VE",
    ]
    .into_iter()
    .map(|x| x.into())
    .collect()
});

static EU_REGIONS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    vec![
        "SE", "UA", "GB", "PL", "PT", "SI", "DE", "IT", "CH", "LT", "GR", "FI", "IS", "AT", "FR",
        "RO", "MD", "HU", "NO", "MK", "BG", "ES", "HR", "NL", "CZ", "EE", "LV", "BE", "DK", "AD",
        "AL", "BA", "BY", "CY", "IE", "LI", "LU", "MC", "ME", "MT", "RS", "SK", "SM", "VA", "XK",
    ]
    .into_iter()
    .map(|x| x.into())
    .collect()
});

static OC_REGIONS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    vec![
        "AU", "NZ", "PG", "FJ", "SB", "VU", "NC", "PF", "GU", "MP", "MH", "PW", "FM", "CK", "WS",
        "KI", "NU", "TO", "TV", "AS",
    ]
    .into_iter()
    .map(|x| x.into())
    .collect()
});

static AF_REGIONS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    vec![
        "EG", "ZA", "NG", "ET", "CD", "TZ", "KE", "SD", "DZ", "UG", "MA", "AO", "GH", "MZ", "MG",
        "CM", "CI", "NE", "BF", "ML",
    ]
    .into_iter()
    .map(|x| x.into())
    .collect()
});

static AS_REGIONS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    vec![
        "CN", "JP", "KR", "ID", "IN", "HK", "MY", "IL", "TH", "QA", "TR", "RU", "VN", "TW", "OM",
        "SG", "AE", "KZ", "PK", "BD", "PH", "IR", "SA", "IQ", "SY", "UZ", "AF", "YE",
    ]
    .into_iter()
    .map(|x| x.into())
    .collect()
});

// Converts regiontype into a list of countries for use with the "geolocation" Vast api parameter
pub fn get_regions(region: RegionType) -> Option<BundleSearchFilterOperator> {
    match region {
        RegionType::NorthAmerica => Some(In(NA_REGIONS.clone())),
        RegionType::SouthAmerica => Some(In(SA_REGIONS.clone())),
        RegionType::Europe => Some(In(EU_REGIONS.clone())),
        RegionType::Oceania => Some(In(OC_REGIONS.clone())),
        RegionType::Africa => Some(In(AF_REGIONS.clone())),
        RegionType::Asia => Some(In(AS_REGIONS.clone())),
        RegionType::Any => None,
    }
}
