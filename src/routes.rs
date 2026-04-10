use std::{sync::Arc, time::Duration};

use arc_swap::ArcSwap;
use axum::{
    Json, Router,
    extract::{Path, State},
    response::IntoResponse,
};
use gtfs_realtime::VehiclePosition;
use gtfs_structures::{GtfsReader, Stop, Trip};
use reqwest::StatusCode;
use serde::Serialize;
use tokio::task::JoinSet;

use crate::{AppState, GtfsData, IncomingEta, update_state_fully, update_state_regularly};

pub async fn stop_eta(
    State(gtfs): State<AppState>,
    Path(stop_code): Path<u16>,
) -> Json<Option<Arc<[IncomingEta]>>> {
    let gtfs = gtfs.load();
    match gtfs.stop_etas.load().get(&stop_code) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn stop_info(
    State(gtfs): State<AppState>,
    Path(stop_code): Path<u16>,
) -> Json<Option<Arc<Stop>>> {
    let gtfs = gtfs.load();
    match gtfs.stops.get(&stop_code) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn stop_info_by_id(
    State(gtfs): State<AppState>,
    Path(stop_id): Path<u32>,
) -> Json<Option<Arc<Stop>>> {
    let gtfs = gtfs.load();
    match gtfs
        .stop_id_to_code
        .get(&stop_id)
        .and_then(|stop_code| gtfs.stops.get(stop_code))
    {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn trip_info(
    State(gtfs): State<AppState>,
    Path(trip_id): Path<u32>,
) -> Json<Option<Arc<Trip>>> {
    let gtfs = gtfs.load();
    match gtfs.trips.get(&trip_id) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn route_info(
    State(gtfs): State<AppState>,
    Path(route_id): Path<String>,
) -> Json<Option<Arc<gtfs_structures::Route>>> {
    let gtfs = gtfs.load();
    match gtfs.routes.get(&route_id) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn vehicles(
    State(gtfs): State<AppState>,
    Path(vehicle_id): Path<u32>,
) -> Json<Option<Arc<VehiclePosition>>> {
    let gtfs = gtfs.load();
    match gtfs.vehicles.load().get(&vehicle_id) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn make_router(
    gtfs_url: &'static str,
    gtfs_vehicles_feed: &'static str,
    gtfs_updates_feed: &'static str,
    ingest_delay: Duration,
) -> (tokio::task::JoinSet<()>, Router<AppState>, AppState) {
    // let GtfsReader::
    let gtfs = GtfsReader::default()
        .read_shapes(false)
        .read_stop_times(true)
        .trim_fields(false)
        .read_from_url_async(gtfs_url)
        .await
        .unwrap();
    let gtfs = GtfsData::new(gtfs);

    // i heard you liked arcs so i put some arcs in your arc
    let state = Arc::new(ArcSwap::from_pointee(gtfs));

    let mut join_set = JoinSet::new();
    join_set.spawn(update_state_regularly(
        Arc::clone(&state),
        ingest_delay,
        gtfs_vehicles_feed,
        gtfs_updates_feed,
    ));
    join_set.spawn(update_state_fully(
        Arc::clone(&state),
        gtfs_url,
        Duration::from_hours(24),
    ));

    (
        join_set,
        Router::new()
            .route("/vehicle/{vehicle_id}", axum::routing::get(vehicles))
            .route("/route/{route_id}", axum::routing::get(route_info))
            .route("/trip/{trip_id}", axum::routing::get(trip_info))
            .route("/stop/by_code/{stop_code}", axum::routing::get(stop_info))
            .route("/stop/by_id/{stop_id}", axum::routing::get(stop_info_by_id))
            .route("/etas/{stop_code}", axum::routing::get(stop_eta)),
        state,
    )
}
