// pub type AppState = Arc<ArcSwap<GtfsData>>;

use std::{sync::Arc, time::Duration};

use arc_swap::ArcSwap;
use gtfs_realtime::FeedMessage;
use gtfs_structures::GtfsReader;
use prost::Message;
use tokio::task::JoinSet;

use crate::GtfsData;

pub trait AgencyInfo: Send + Sync + Clone + 'static {
    fn gtfs_descriptor(&self) -> &str;
    fn vehicles_feed(&self) -> &str;
    fn updates_feed(&self) -> &str;
    fn rt_refresh_interval(&self) -> Duration;
    fn full_refresh_interval(&self) -> Duration;
}
// let (ttc_task, ttc_router, ttc_router_state) = ttc_api::routes::make_router(, , , Duration::from_secs(30)).await;

#[derive(Clone)]
pub struct TTC;

impl AgencyInfo for TTC {
    fn gtfs_descriptor(&self) -> &str {
        "https://ckan0.cf.opendata.inter.prod-toronto.ca/dataset/b811ead4-6eaf-4adb-8408-d389fb5a069c/resource/c920e221-7a1c-488b-8c5b-6d8cd4e85eaf/download/Complete%20GTFS.zip"
    }

    fn vehicles_feed(&self) -> &str {
        "https://gtfsrt.ttc.ca/vehicles/position?format=binary"
    }

    fn updates_feed(&self) -> &str {
        "https://gtfsrt.ttc.ca/trips/update?format=binary"
    }

    fn rt_refresh_interval(&self) -> Duration {
        Duration::from_secs(30)
    }

    fn full_refresh_interval(&self) -> Duration {
        Duration::from_hours(24)
    }
}

#[derive(Clone)]
pub struct GoTransit {
    gtfs_vehicles: String,
    gtfs_tripupdates: String,
}

impl GoTransit {
    pub fn new(api_key: String) -> GoTransit {
        GoTransit {
            gtfs_tripupdates: format!(
                "https://api.openmetrolinx.com/OpenDataAPI/api/V1/Gtfs.proto/Feed/TripUpdates?key={api_key}"
            ),
            gtfs_vehicles: format!(
                "https://api.openmetrolinx.com/OpenDataAPI/api/V1/Gtfs.proto/Feed/VehiclePosition?key={api_key}"
            ),
        }
    }
}

impl AgencyInfo for GoTransit {
    fn gtfs_descriptor(&self) -> &str {
        "https://assets.metrolinx.com/raw/upload/Documents/Metrolinx/Open%20Data/GO-GTFS.zip"
    }

    fn vehicles_feed(&self) -> &str {
        &self.gtfs_vehicles
    }

    fn updates_feed(&self) -> &str {
        &self.gtfs_tripupdates
    }

    fn rt_refresh_interval(&self) -> Duration {
        Duration::from_secs(60)
    }

    fn full_refresh_interval(&self) -> Duration {
        Duration::from_hours(24)
    }
}

#[derive(Clone)]
pub struct UnionPearson {
    gtfs_vehicles: String,
    gtfs_tripupdates: String,
}

impl UnionPearson {
    pub fn new(api_key: String) -> UnionPearson {
        UnionPearson {
            gtfs_tripupdates: format!(
                "https://api.openmetrolinx.com/OpenDataAPI/api/V1/UP/Gtfs.proto/Feed/TripUpdates?key={api_key}"
            ),
            gtfs_vehicles: format!(
                "https://api.openmetrolinx.com/OpenDataAPI/api/V1/UP/Gtfs.proto/Feed/VehiclePosition?key={api_key}"
            ),
        }
    }
}

impl AgencyInfo for UnionPearson {
    fn gtfs_descriptor(&self) -> &str {
        "https://assets.metrolinx.com/raw/upload/Documents/Metrolinx/Open%20Data/UP-GTFS.zip"
    }

    fn vehicles_feed(&self) -> &str {
        &self.gtfs_vehicles
    }

    fn updates_feed(&self) -> &str {
        &self.gtfs_tripupdates
    }

    fn rt_refresh_interval(&self) -> Duration {
        Duration::from_secs(60)
    }

    fn full_refresh_interval(&self) -> Duration {
        Duration::from_hours(24)
    }
}

pub struct AgencyState<A: AgencyInfo> {
    info: Arc<A>,
    pub gtfs: Arc<ArcSwap<GtfsData>>,
}

impl<A: AgencyInfo> Clone for AgencyState<A> {
    fn clone(&self) -> Self {
        Self {
            info: Arc::clone(&self.info),
            gtfs: Arc::clone(&self.gtfs),
        }
    }
}

impl<A: AgencyInfo> AgencyState<A> {
    pub async fn new(info: A) -> Self {
        let reader = GtfsReader::default()
            .read_shapes(false)
            .read_stop_times(true)
            .read_from_url_async(info.gtfs_descriptor())
            .await
            .unwrap();

        let gtfs = GtfsData::new(reader);

        AgencyState {
            info: Arc::new(info),
            gtfs: Arc::new(ArcSwap::from_pointee(gtfs)),
        }
    }

    pub async fn spawn_tasks(&self, join_set: &mut JoinSet<()>) {
        let self1 = self.clone();
        let self2 = self.clone();

        let _ = join_set.spawn(async move {
            self1.realtime_state_update().await;
        });

        let _ = join_set.spawn(async move {
            self2.full_state_update().await;
        });
    }

    pub async fn realtime_state_update(&self) {
        let client = reqwest::Client::new();

        async fn ingest_once(
            gtfs: &GtfsData,
            client: &reqwest::Client,
            vehicles_feed: &str,
            updates_feed: &str,
        ) -> anyhow::Result<()> {
            let vehicles_feed = client.get(vehicles_feed).send().await?.bytes().await?;
            let updates_feed = client.get(updates_feed).send().await?.bytes().await?;

            let vehicles_feed = FeedMessage::decode(vehicles_feed)?;
            let updates_feed = FeedMessage::decode(updates_feed)?;

            gtfs.ingest(vehicles_feed, updates_feed);

            Ok(())
        }

        let _ = ingest_once(
            &self.gtfs.load_full(),
            &client,
            self.info.vehicles_feed(),
            self.info.updates_feed(),
        )
        .await;

        loop {
            tokio::time::sleep(self.info.rt_refresh_interval()).await;

            match ingest_once(
                &self.gtfs.load_full(),
                &client,
                self.info.vehicles_feed(),
                self.info.updates_feed(),
            )
            .await
            {
                Ok(_) => tracing::info!("updated gtfs feed"),
                Err(e) => {
                    tracing::error!("couldn't ingest gtfs-rt: {e}");
                }
            }
        }
    }

    pub async fn full_state_update(&self) {
        loop {
            tokio::time::sleep(self.info.full_refresh_interval()).await;
            tracing::info!("updating full gtfs state");

            match GtfsReader::default()
                .read_shapes(false)
                .read_stop_times(true)
                .read_from_url_async(self.info.gtfs_descriptor())
                .await
            {
                Ok(v) => {
                    let data = GtfsData::new(v);
                    self.gtfs.store(Arc::new(data));
                }
                Err(e) => {
                    tracing::error!("failed to reload gtfs data: {e}");
                }
            };
        }
    }
}

// pub async fn update_state_regularly(
//     gtfs: AppState,
//     time: Duration,
//     vehicles_feed_url: &'static str,
//     updates_feed_url: &'static str,
// ) {

// }
