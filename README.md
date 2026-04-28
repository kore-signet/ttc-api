# simple api for Toronto Transit Commission (TTC), GO Transit & UP Express ETAs 

hosted versions:
- https://ttc.belgard.online
- https://ttc-http.belgard.online (no https)

## supported agencies
- `ttc` (Toronto Transit Commission)
- `go` (GO Transit)
- `up` (Union-Pearson Express)

## routes

### `GET /<agency>/etas/<stop_code>` | `GET /<agency>/etas/by_id/<stop_id>`

**TTC**: use stop code as available on ttc stop signs. data refreshed every 30s
**GO**: use stop id as available on GO transit website with the by_id version of the endpoint. data refreshed every 60s

#### schema
```rust
pub type Res = &[IncomingEta];

pub struct IncomingEta {
    pub trip_id: u32,
    pub route_id: str,
    pub headsign: str,
    pub arrival_time: Option<i64>, 
    pub departure_time: Option<i64>,
    pub bikes_allowed: gtfs_structures::BikesAllowedType,
    pub stop_wheelchair_boarding: gtfs_structures::Availability,
    pub vehicle: Option<LimitedVehicleData>
}

pub struct LimitedVehicleData {
    pub vehicle_id: u32,
    pub occupancy: OccupancyStatus,
    pub wheelchair_accessible: WheelchairAccessible,
    pub position: Option<Position>
}
```

#### sample
```json
[
  {
    "trip_id": 16409020,
    "route_id": "510",
    "headsign": "North - 510 Spadina towards Spadina Station",
    "time": 1775781026,
    "bikes_allowed": "0",
    "stop_wheelchair_boarding": "1",
    "vehicle": {
      "vehicle_id": 4446,
      "occupancy": "empty",
      "wheelchair_accessible": "no_value",
      "position": {
        "latitude": 43.639797,
        "longitude": -79.38092,
        "bearing": 76.0,
        "odometer": null,
        "speed": 6.7056
      }
    }
  }
]
```

### `GET /<agency>/stop/by_code/<stop_code>`
uses stop code as available on ttc stop signs. data refreshed infrequently (once every 24 hours)

#### schema
see [gtfs-structures::Stop](https://docs.rs/gtfs-structures/latest/gtfs_structures/struct.Stop.html)

#### sample
`/<agency>/stop/by_code/6864`:
```json
{
  "stop_id": "24",
  "stop_code": "6864",
  "stop_name": "Queens Quay West at Rees St West Side",
  "stop_desc": null,
  "location_type": "0",
  "parent_station": null,
  "zone_id": null,
  "stop_url": null,
  "stop_lon": "-79.387157",
  "stop_lat": "43.63876",
  "stop_timezone": null,
  "wheelchair_boarding": "1",
  "level_id": null,
  "platform_code": null,
  "tts_stop_name": null
}
```

### `GET /<agency>/stop/by_id/<stop_id>`
same as prior route, but uses GTFS id instead of human-facing stop code.

### `GET /<agency>/trip/<trip_id>`
data refreshed infrequently (once every 24 hours).

#### schema
see [gtfs-structures::Trip](https://docs.rs/gtfs-structures/latest/gtfs_structures/struct.Trip.html)

#### sample
`/<agency>/trip/123532020`:
```json
{
  "id": "123532020",
  "service_id": "1",
  "route_id": "509",
  "stop_times": [
    {
      "arrival_time": 75180,
      "stop": {
        "stop_id": "1656",
        "stop_code": "10935",
        "stop_name": "Union Station Streetcar Platform",
        "stop_desc": null,
        "location_type": "0",
        "parent_station": null,
        "zone_id": null,
        "stop_url": null,
        "stop_lon": "-79.379223",
        "stop_lat": "43.645641",
        "stop_timezone": null,
        "wheelchair_boarding": "1",
        "level_id": null,
        "platform_code": null,
        "tts_stop_name": null
      },
      "departure_time": 75180,
      "pickup_type": "0",
      "drop_off_type": "0",
      "stop_sequence": 1,
      "stop_headsign": "509 HARBOURFRONT TO EXHIBITION",
      "continuous_pickup": "1",
      "continuous_drop_off": "1",
      "shape_dist_traveled": 0.0,
      "timepoint": "1"
    },
    ...
  ],
  "shape_id": "shp-509-53",
  "trip_headsign": "West - 509 Harbourfront towards Exhibition",
  "trip_short_name": null,
  "direction_id": "1",
  "block_id": "5090440",
  "wheelchair_accessible": "2",
  "bikes_allowed": "0",
  "frequencies": []
}
```

### `GET /<agency>/route/<route_id>`
data refreshed infrequently (once every 24 hours).

#### schema
see [gtfs-structures::Route](https://docs.rs/gtfs-structures/latest/gtfs_structures/struct.Route.html)

#### sample
`/<agency>/route/509`:
```json
{
  "route_id": "509",
  "route_short_name": "509",
  "route_long_name": "Harbourfront",
  "route_desc": null,
  "route_type": 0,
  "route_url": null,
  "agency_id": "1",
  "route_sort_order": null,
  "route_color": "ED1C24",
  "route_text_color": "FFFFFF",
  "continuous_pickup": "1",
  "continuous_drop_off": "1"
}
```

### `GET /<agency>/vehicle/<vehicle_id>`
data refreshed every 30 seconds.

#### schema
see [gtfs-realtime::VehiclePosition](https://docs.rs/gtfs-realtime/latest/gtfs_realtime/struct.VehiclePosition.html)

#### sample
`/<agency>/vehicle/4410`:
```json
{
  "trip": {
    "trip_id": "75799020",
    "route_id": "509",
    "direction_id": null,
    "start_time": null,
    "start_date": null,
    "schedule_relationship": 0,
    "modified_trip": null
  },
  "vehicle": {
    "id": "4410",
    "label": null,
    "license_plate": null,
    "wheelchair_accessible": null
  },
  "position": {
    "latitude": 43.637623,
    "longitude": -79.392044,
    "bearing": 71.0,
    "odometer": null,
    "speed": 2.2352
  },
  "current_stop_sequence": 8,
  "stop_id": "5956",
  "current_status": 0,
  "timestamp": 1775781830,
  "congestion_level": null,
  "occupancy_status": 0,
  "occupancy_percentage": null,
  "multi_carriage_details": []
}
```

## stop codes for UP Express
- Weston: WE
- Union Station: UN
- Pearson Airport: PA
- Mount Dennis: MD
- Bloor: BL