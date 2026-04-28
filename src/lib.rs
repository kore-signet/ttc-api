use std::sync::Arc;

use ahash::AHashMap;
use arc_swap::ArcSwap;
use gtfs_realtime::{
    FeedMessage, Position, VehiclePosition, vehicle_descriptor::WheelchairAccessible,
    vehicle_position::OccupancyStatus,
};
use gtfs_structures::{Route, Stop, Trip};
use nohash_hasher::IntMap;
use serde::Serialize;
use smol_str::{SmolStr, ToSmolStr};
use tracing::info;

pub mod agencies;
pub mod routes;

// #[derive(Clone)]
pub struct GtfsData {
    pub stop_etas: ArcSwap<AHashMap<SmolStr, Arc<[IncomingEta]>>>,
    pub trips: AHashMap<SmolStr, Arc<Trip>>,
    pub stops: AHashMap<SmolStr, Arc<Stop>>,
    pub routes: AHashMap<SmolStr, Arc<Route>>,
    // stop_id_to_code: AHashMap<SmolStr, u32>,
    stop_code_to_id: IntMap<u32, SmolStr>,
    pub vehicles: ArcSwap<IntMap<u32, Arc<VehiclePosition>>>,
}

#[derive(Debug, Serialize)]
pub struct IncomingEta {
    pub trip_id: SmolStr,
    pub route_id: SmolStr,
    pub headsign: SmolStr,
    pub arrival_time: Option<i64>,
    pub departure_time: Option<i64>,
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
        let mut stop_code_to_id = IntMap::default();
        let mut stops = AHashMap::default();

        for stop in gtfs_defs.stops.values() {
            let stop_id = stop.id.to_smolstr();

            if let Some(stop_code) = stop.code.as_ref().and_then(|v| v.parse::<u32>().ok()) {
                stop_code_to_id.insert(stop_code, stop_id.clone());
            } else {
                info!("failed to parse stop code: {:?}, {:?}", stop.code, &stop);
            };

            stops.insert(stop_id, Arc::clone(stop));
        }

        let mut routes = AHashMap::new();

        for route in gtfs_defs.routes.into_values() {
            routes.insert(route.id.to_smolstr(), Arc::new(route));
        }

        let mut trips = AHashMap::default();
        for trip in gtfs_defs.trips.into_values() {
            // let Ok(trip_id) = trip.id.parse::<u32>() else {
            // info!("failed to parse trip id: {:?}", trip.id);
            // continue;
            // };
            trips.insert(trip.id.to_smolstr(), Arc::new(trip));
        }

        GtfsData {
            stop_etas: ArcSwap::from_pointee(AHashMap::default()),
            trips,
            stops,
            stop_code_to_id,
            routes,
            vehicles: ArcSwap::from_pointee(IntMap::default()),
        }
    }

    pub fn ingest(&self, vehicle_feed: FeedMessage, stop_feed: FeedMessage) {
        let mut vehicles =
            IntMap::with_capacity_and_hasher(self.vehicles.load().len(), Default::default());
        let mut stop_etas = AHashMap::<SmolStr, Vec<IncomingEta>>::with_capacity_and_hasher(
            self.stops.len(),
            Default::default(),
        );

        for vehicle in vehicle_feed.entity.into_iter().filter_map(|v| v.vehicle) {
            let Some(vehicle_desc) = vehicle.vehicle.as_ref() else {
                info!("missing vehicle desc");
                continue;
            };
            let Ok(vehicle_id) = vehicle_desc.id().parse::<u32>() else {
                info!("failed to parse vehicle id: {}", vehicle_desc.id());
                continue;
            };
            vehicles.insert(vehicle_id, Arc::new(vehicle));
        }

        for trip_update in stop_feed.entity.into_iter().filter_map(|v| v.trip_update) {
            let trip_id = trip_update.trip.trip_id.as_deref().unwrap();
            let Some(trip) = self.trips.get(trip_id) else {
                info!("missing trip {trip_id}");
                continue;
            };
            let route_id = trip.route_id.to_smolstr();
            let Some(headsign) = trip.trip_headsign.as_ref().map(|v| v.to_smolstr()) else {
                info!("missing headsign");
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
                    position: vehicle.position,
                }))
            });

            for stop in trip_update.stop_time_update {
                let Some(stop_code) = stop.stop_id.as_deref() else {
                    info!("failed to parse stop, missing stop_id");
                    continue;
                };
                let Some(stop_data) = self.stops.get(stop_code) else {
                    continue;
                };

                tracing::trace!("added eta for {}", headsign);
                stop_etas
                    .entry(stop_code.to_smolstr())
                    .or_default()
                    .push(IncomingEta {
                        trip_id: trip_id.to_smolstr(),
                        route_id: route_id.clone(),
                        headsign: headsign.clone(),
                        arrival_time: stop.arrival.and_then(|v| v.time),
                        departure_time: stop.departure.and_then(|v| v.time),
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
