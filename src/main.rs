
use axum::Router;
use tokio::task::JoinSet;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use ttc_api::{
    agencies::{AgencyState, GoTransit, TTC, UnionPearson},
    routes::{AcquireAgencyState, make_router},
};

#[derive(Clone)]
pub struct ApiState {
    go: AgencyState<GoTransit>,
    ttc: AgencyState<TTC>,
    up: AgencyState<UnionPearson>
}

impl AcquireAgencyState<TTC> for ApiState {
    fn load(&self) -> arc_swap::Guard<std::sync::Arc<ttc_api::GtfsData>> {
        self.ttc.gtfs.load()
    }
}

impl AcquireAgencyState<GoTransit> for ApiState {
    fn load(&self) -> arc_swap::Guard<std::sync::Arc<ttc_api::GtfsData>> {
        self.go.gtfs.load()
    }
}

impl AcquireAgencyState<UnionPearson> for ApiState {
    fn load(&self) -> arc_swap::Guard<std::sync::Arc<ttc_api::GtfsData>> {
        self.up.gtfs.load()
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let router = Router::new();

    let state = ApiState {
        ttc: AgencyState::new(TTC).await,
        go: AgencyState::new(GoTransit::new(std::env::var("GO_TRANSIT_KEY").unwrap())).await,
        up: AgencyState::new(UnionPearson::new(std::env::var("GO_TRANSIT_KEY").unwrap())).await,
    };

    let mut tasks = JoinSet::new();
    state.ttc.spawn_tasks(&mut tasks).await;
    state.go.spawn_tasks(&mut tasks).await;
    state.up.spawn_tasks(&mut tasks).await;

    let router = router
        // .nest("/ttc/", ttc_router)
        .nest("/ttc/", make_router::<TTC, ApiState>())
        .nest("/go/", make_router::<GoTransit, ApiState>())
        .nest("/up/", make_router::<UnionPearson, ApiState>())
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    let serve = axum::serve(listener, router);
    tracing::info!("running!");
    tokio::join!(serve, tasks.join_all());
}
