use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
};
use gtfs_realtime::VehiclePosition;
use gtfs_structures::{Route, Stop, Trip};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

use crate::{GtfsData, IncomingEta, agencies::AgencyInfo};

pub trait AcquireAgencyState<T: AgencyInfo>: Send + Sync + Clone + 'static {
    fn load(&self) -> arc_swap::Guard<Arc<GtfsData>>;
}

#[derive(Serialize, Deserialize)]
pub struct Page {
    #[serde(default)]
    pub page: usize,
}

// pub async fn all_trips<T: AcquireAgencyState<A>, A: AgencyInfo>
// (
//     State(gtfs): State<T>,
//     Query(Page { page }): Query<Page>
// ) -> Json<Vec<Arc<Trip>>> {
//     let gtfs = gtfs.load();
//     Json(gtfs.trips.values().skip(page * 100).take(100).cloned().collect())
// }

pub async fn all_routes<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Query(Page { page }): Query<Page>,
) -> Json<Vec<Arc<Route>>> {
    let gtfs = gtfs.load();
    Json(
        gtfs.routes
            .values()
            .skip(page * 100)
            .take(100)
            .cloned()
            .collect(),
    )
}

pub async fn stop_eta<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Path(stop_code): Path<u32>,
) -> Json<Option<Arc<[IncomingEta]>>> {
    let gtfs = gtfs.load();
    let Some(stop_code) = gtfs.stop_code_to_id.get(&stop_code) else {
        return Json(None);
    };

    match gtfs.stop_etas.load().get(stop_code) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn stop_eta_by_id<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Path(stop_code): Path<SmolStr>,
) -> Json<Option<Arc<[IncomingEta]>>> {
    let gtfs = gtfs.load();
    match gtfs.stop_etas.load().get(&stop_code) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn stop_info<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Path(stop_code): Path<u32>,
) -> Json<Option<Arc<Stop>>> {
    let gtfs = gtfs.load();

    let Some(stop_code) = gtfs.stop_code_to_id.get(&stop_code) else {
        return Json(None);
    };

    match gtfs.stops.get(stop_code) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn stop_info_by_id<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Path(stop_id): Path<SmolStr>,
) -> Json<Option<Arc<Stop>>> {
    let gtfs = gtfs.load();
    match gtfs.stops.get(&stop_id) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn trip_info<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Path(trip_id): Path<SmolStr>,
) -> Json<Option<Arc<Trip>>> {
    let gtfs = gtfs.load();
    match gtfs.trips.get(&trip_id) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn route_info<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Path(route_id): Path<SmolStr>,
) -> Json<Option<Arc<gtfs_structures::Route>>> {
    let gtfs = gtfs.load();
    match gtfs.routes.get(&route_id) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub async fn vehicles<T: AcquireAgencyState<A>, A: AgencyInfo>(
    State(gtfs): State<T>,
    Path(vehicle_id): Path<u32>,
) -> Json<Option<Arc<VehiclePosition>>> {
    let gtfs = gtfs.load();
    match gtfs.vehicles.load().get(&vehicle_id) {
        Some(v) => Json(Some(Arc::clone(v))),
        None => Json(None),
    }
}

pub fn make_router<A: AgencyInfo + 'static, T: AcquireAgencyState<A>>(// gtfs_url: &'static str,
    // gtfs_vehicles_feed: &'static str,
    // gtfs_updates_feed: &'static str,
    // ingest_delay: Duration,
) -> Router<T> {
    // let GtfsReader::
    // let gtfs = GtfsReader::default()
    //     .read_shapes(false)
    //     .read_stop_times(true)
    //     .trim_fields(false)
    //     .read_from_url_async(gtfs_url)
    //     .await
    //     .unwrap();
    // let gtfs = GtfsData::new(gtfs);

    // // i heard you liked arcs so i put some arcs in your arc
    // let state = Arc::new(ArcSwap::from_pointee(gtfs));

    // let mut join_set = JoinSet::new();
    // join_set.spawn(update_state_regularly(
    //     Arc::clone(&state),
    //     ingest_delay,
    //     gtfs_vehicles_feed,
    //     gtfs_updates_feed,
    // ));
    // join_set.spawn(update_state_fully(
    //     Arc::clone(&state),
    //     gtfs_url,
    //     Duration::from_hours(24),
    // ));

    // (
    // join_set,
    Router::new()
        .route(
            "/vehicle/{vehicle_id}",
            axum::routing::get(vehicles::<T, A>),
        )
        .route("/route/{route_id}", axum::routing::get(route_info::<T, A>))
        .route("/trip/{trip_id}", axum::routing::get(trip_info::<T, A>))
        .route(
            "/stop/by_code/{stop_code}",
            axum::routing::get(stop_info::<T, A>),
        )
        .route(
            "/stop/by_id/{stop_id}",
            axum::routing::get(stop_info_by_id::<T, A>),
        )
        .route("/etas/{stop_code}", axum::routing::get(stop_eta::<T, A>))
        .route(
            "/etas/by_code/{stop_code}",
            axum::routing::get(stop_eta::<T, A>),
        )
        .route(
            "/etas/by_id/{stop_code}",
            axum::routing::get(stop_eta_by_id::<T, A>),
        )
        .route("/all_routes", axum::routing::get(all_routes::<T, A>))
    // .route("/all_trips", axum::routing::get(all_trips::<T, A>))

    // state,
    // )
}
