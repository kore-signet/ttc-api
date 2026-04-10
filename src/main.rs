use std::time::Duration;

use axum::Router;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let router = Router::new();
    let (ttc_task, ttc_router, ttc_router_state) = ttc_api::routes::make_router("https://ckan0.cf.opendata.inter.prod-toronto.ca/dataset/b811ead4-6eaf-4adb-8408-d389fb5a069c/resource/c920e221-7a1c-488b-8c5b-6d8cd4e85eaf/download/Complete%20GTFS.zip", "https://gtfsrt.ttc.ca/vehicles/position?format=binary", "https://gtfsrt.ttc.ca/trips/update?format=binary", Duration::from_secs(30)).await;
    let router = router
        .nest("/ttc/", ttc_router)
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(ttc_router_state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    let serve = axum::serve(listener, router);
    tracing::info!("running!");
    tokio::join!(serve, ttc_task.join_all());
}

// fn main() {
//     let gtfs_defs = gtfs_structures::GtfsReader::default()
//     .read_stop_times(false)
//     .read_shapes(false)
//     .trim_fields(false)
//     .read_from_path("./SurfaceGTFS.zip")
//     .unwrap();
//     println!("{:?}", gtfs_defs.get_stop("6864").unwrap());
//     println!("{:?}", gtfs_defs.get_trip("60332020").unwrap());

//     let feed_message = std::fs::read("update.pb").unwrap();
//     let stop_feed = gtfs_realtime::FeedMessage::decode(&feed_message[..]).unwrap();

//     let vehicles_feed = gtfs_realtime::FeedMessage::decode(&*std::fs::read("position.pb").unwrap()).unwrap();

//     let gtfs = GtfsData::new(gtfs_defs);
//     let ingest_time = Instant::now();
//     gtfs.ingest(vehicles_feed, stop_feed);
//     println!("ingested in {:?}", ingest_time.elapsed());

//     println!("{}", serde_json::to_string_pretty(&gtfs.stop_etas.load()[&8126]).unwrap());

//     // let mut vehicle_occupancy: IntMap<u32, OccupancyStatus> = IntMap::default();
//     // for entity in vehicles_feed.entity {
//     //     let Some(vehicle) = entity.vehicle else { continue };
//     //     let Some(vehicle_desc) = vehicle.vehicle.as_ref() else { continue };
//     //     let Some(vehicle_id) = vehicle_desc.id.as_ref().and_then(|v| v.parse::<u32>().ok()) else { continue };
//     //     vehicle_occupancy.insert(vehicle_id, vehicle.occupancy_status());
//     // }

//     // let mut stop_etas: IntMap<u16, Vec<IncomingEta>> = IntMap::default();

//     // for entity in stop_feed.entity {
//     //     let Some(trip_update) = entity.trip_update else { continue; };

//     //     let Ok(trip) = gtfs_defs.get_trip(trip_update.trip.trip_id()) else { continue };
//     //     let route_id = trip.route_id.to_smolstr();
//     //     let headsign = trip.trip_headsign.as_ref().unwrap().to_smolstr();
//     //     let Some(vehicle) = trip_update.vehicle.as_ref() else { continue };

//     //     let vehicle_id = vehicle.id().parse::<u32>().unwrap();

//     //     let trip_id = trip_update.trip.trip_id().parse::<u32>().unwrap();

//     //     // trip.
//     //     println!("trip: {}", trip.trip_headsign.as_ref().unwrap());
//     //     for stop in trip_update.stop_time_update {
//     //         let Some(arrival) = stop.arrival else { continue };
//     //         let stop_gtfs = gtfs_defs.get_stop(stop.stop_id()).unwrap();

//     //         let Some(stop_code) = stop_gtfs.code.as_ref().unwrap().parse::<u16>().ok() else { continue };

//     //         let incoming = IncomingEta {
//     //             trip_id,
//     //             route_id: route_id.clone(),
//     //             headsign: headsign.clone(),
//     //             time: arrival.time(),
//     //             vehicle_id,
//     //             bikes_allowed: trip.bikes_allowed,
//     //             vehicle_wheelchair_boarding: trip.wheelchair_accessible,
//     //             stop_wheelchair_boarding: stop_gtfs.wheelchair_boarding,
//     //             occupancy: vehicle_occupancy[&vehicle_id],
//     //         };

//     //         stop_etas.entry(stop_code).or_default().push(incoming);
//     //     }
//     // }

//     // let mut stop_map = IntMap::default();
//     // for stop in gtfs_defs.stops.values() {
//     //     let Some(code) = stop.code.as_ref().and_then(|v| v.parse::<u16>().ok()) else { continue };
//     //     stop_map.insert(code, stop.as_ref().clone());
//     // }

//     // let mut trip_map = IntMap::default();
//     // for trip in gtfs_defs.trips.values() {
//     //     let Some(trip_id) = trip.id.parse::<u32>().ok() else { continue };
//     //     trip_map.insert(trip_id, trip.clone());
//     // }

//     // let mut route_map = HashMap::default();
//     // for route in gtfs_defs.routes.values() {
//     //     route_map.insert(route.id.to_smolstr(), route.clone());
//     // }

//     // let data = GtfsData {
//     //     stop_etas,
//     //     trips: trip_map,
//     //     stops: stop_map,
//     //     routes: route_map,
//     // };
//     // GtfsData

//     // println!("{:#?}", &data.stop_etas[&8126]);
// }

// #[tokio::main]
// fn main() {

// }
