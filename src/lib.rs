use std::{
    collections::HashMap,
    hash::Hash,
    sync::Arc,
    time::{Duration, Instant},
};

use arc_swap::ArcSwap;
use gtfs_realtime::{
    FeedMessage, Position, VehiclePosition, vehicle_descriptor::WheelchairAccessible,
    vehicle_position::OccupancyStatus,
};
use gtfs_structures::{GtfsReader, Route, Stop, Trip};
use nohash_hasher::IntMap;
use prost::Message;
use serde::Serialize;
use smol_str::{SmolStr, ToSmolStr};

pub mod routes;

// #[derive(Clone)]
pub struct GtfsData {
    pub stop_etas: ArcSwap<IntMap<u16, Arc<[IncomingEta]>>>,
    pub trips: IntMap<u32, Arc<Trip>>,
    pub stops: IntMap<u16, Arc<Stop>>,
    pub routes: HashMap<String, Arc<Route>>,
    stop_id_to_code: IntMap<u32, u16>,
    pub vehicles: ArcSwap<IntMap<u32, Arc<VehiclePosition>>>,
}

#[derive(Debug, Serialize)]
pub struct IncomingEta {
    pub trip_id: u32,
    pub route_id: SmolStr,
    pub headsign: SmolStr,
    pub time: i64,
    pub bikes_allowed: gtfs_structures::BikesAllowedType,
    pub stop_wheelchair_boarding: gtfs_structures::Availability,
    pub vehicle: Option<Arc<LimitedVehicleData>>,
}

#[derive(Debug, Serialize)]
pub struct LimitedVehicleData {
    pub vehicle_id: u32,
    pub occupancy: OccupancyStatus,
    pub wheelchair_accessible: WheelchairAccessible,
    pub position: Option<Position>,
}

impl GtfsData {
    pub fn new(gtfs_defs: gtfs_structures::Gtfs) -> GtfsData {
        let mut stop_id_to_code = IntMap::default();
        let mut stops = IntMap::default();

        for stop in gtfs_defs.stops.values() {
            let Ok(stop_id) = stop.id.parse::<u32>() else {
                continue;
            };
            let Some(stop_code) = stop.code.as_ref().and_then(|v| v.parse::<u16>().ok()) else {
                continue;
            };

            stop_id_to_code.insert(stop_id, stop_code);
            stops.insert(stop_code, Arc::clone(stop));
        }

        let mut routes = HashMap::new();

        for route in gtfs_defs.routes.into_values() {
            routes.insert(route.id.clone(), Arc::new(route));
        }

        let mut trips = IntMap::default();
        for trip in gtfs_defs.trips.into_values() {
            let Ok(trip_id) = trip.id.parse::<u32>() else {
                continue;
            };
            trips.insert(trip_id, Arc::new(trip));
        }

        GtfsData {
            stop_etas: ArcSwap::from_pointee(IntMap::default()),
            trips,
            stops,
            stop_id_to_code,
            routes,
            vehicles: ArcSwap::from_pointee(IntMap::default()),
        }
    }

    pub fn ingest(&self, vehicle_feed: FeedMessage, stop_feed: FeedMessage) {
        let mut vehicles =
            IntMap::with_capacity_and_hasher(self.vehicles.load().len(), Default::default());
        let mut stop_etas = IntMap::<u16, Vec<IncomingEta>>::with_capacity_and_hasher(
            self.stops.len(),
            Default::default(),
        );

        for vehicle in vehicle_feed.entity.into_iter().filter_map(|v| v.vehicle) {
            let Some(vehicle_desc) = vehicle.vehicle.as_ref() else {
                continue;
            };
            let Ok(vehicle_id) = vehicle_desc.id().parse::<u32>() else {
                continue;
            };
            vehicles.insert(vehicle_id, Arc::new(vehicle));
        }

        for trip_update in stop_feed.entity.into_iter().filter_map(|v| v.trip_update) {
            let Some(trip_id) = trip_update
                .trip
                .trip_id
                .as_ref()
                .and_then(|v| v.parse::<u32>().ok())
            else {
                continue;
            };
            let Some(trip) = self.trips.get(&trip_id) else {
                continue;
            };
            let route_id = trip.route_id.to_smolstr();
            let Some(headsign) = trip.trip_headsign.as_ref().map(|v| v.to_smolstr()) else {
                continue;
            };
            let vehicle = trip_update
                .vehicle
                .as_ref()
                .and_then(|v| v.id().parse::<u32>().ok())
                .and_then(|id| vehicles.get(&id))
                .cloned();

            let vehicle = vehicle.and_then(|vehicle| {
                Some(Arc::new(LimitedVehicleData {
                    vehicle_id: vehicle.vehicle.as_ref()?.id.as_ref()?.parse::<u32>().ok()?,
                    occupancy: vehicle.occupancy_status(),
                    wheelchair_accessible: vehicle.vehicle.as_ref()?.wheelchair_accessible(),
                    position: vehicle.position.clone(),
                }))
            });

            for stop in trip_update.stop_time_update {
                let Some(arrival) = stop.arrival else {
                    continue;
                };
                let Some(stop_code) = stop
                    .stop_id
                    .and_then(|v| v.parse::<u32>().ok())
                    .and_then(|v| self.stop_id_to_code.get(&v))
                else {
                    continue;
                };
                let Some(stop_data) = self.stops.get(stop_code) else {
                    continue;
                };

                stop_etas.entry(*stop_code).or_default().push(IncomingEta {
                    trip_id,
                    route_id: route_id.clone(),
                    headsign: headsign.clone(),
                    time: arrival.time(),
                    vehicle: vehicle.clone(),
                    bikes_allowed: trip.bikes_allowed,
                    stop_wheelchair_boarding: stop_data.wheelchair_boarding,
                });
            }
        }

        let stop_etas = stop_etas.into_iter().map(|(k, v)| (k, v.into())).collect();

        self.vehicles.store(Arc::new(vehicles));
        self.stop_etas.store(Arc::new(stop_etas));
    }
}

pub type AppState = Arc<ArcSwap<GtfsData>>;

pub async fn update_state_regularly(
    gtfs: AppState,
    time: Duration,
    vehicles_feed_url: &'static str,
    updates_feed_url: &'static str,
) {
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

    ingest_once(
        &gtfs.load_full(),
        &client,
        vehicles_feed_url,
        updates_feed_url,
    )
    .await;

    loop {
        tokio::time::sleep(time).await;

        match ingest_once(
            &gtfs.load_full(),
            &client,
            vehicles_feed_url,
            updates_feed_url,
        )
        .await
        {
            Ok(v) => tracing::info!("updated gtfs feed"),
            Err(e) => {
                tracing::error!("couldn't ingest gtfs-rt: {e}");
            }
        }
    }
}

pub async fn update_state_fully(gtfs: AppState, gtfs_url: &'static str, time: Duration) {
    loop {
        tokio::time::sleep(time).await;
        tracing::info!("updating full gtfs state");

        match GtfsReader::default()
            .read_shapes(false)
            .read_stop_times(true)
            .read_from_url_async(gtfs_url)
            .await
        {
            Ok(v) => {
                let data = GtfsData::new(v);
                gtfs.store(Arc::new(data));
            }
            Err(e) => {
                tracing::error!("failed to reload gtfs data: {e}");
            }
        };
    }
}
