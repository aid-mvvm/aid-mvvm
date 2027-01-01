use aid_mvvm_core::{ApiMethod, ApiRequest, ApiResponse};

struct SubDetailData {
    id: &'static str,
    title: &'static str,
    summary: &'static str,
    body: &'static str,
}

struct ItemData {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    body: &'static str,
    sub_details: &'static [SubDetailData],
}

struct CollectionData {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    items: &'static [ItemData],
}

const DET_1: SubDetailData = SubDetailData {
    id: "det-1",
    title: "First detail",
    summary: "Summary of the first detail.",
    body: "Body of the first detail.",
};
const DET_2: SubDetailData = SubDetailData {
    id: "det-2",
    title: "Second detail",
    summary: "Summary of the second detail.",
    body: "Body of the second detail.",
};
const DET_3: SubDetailData = SubDetailData {
    id: "det-3",
    title: "Third detail",
    summary: "Summary of the third detail.",
    body: "Body of the third detail.",
};

const COLLECTIONS: &[CollectionData] = &[
    CollectionData {
        id: "col-1",
        title: "Collection One",
        subtitle: "First bundled collection",
        items: &[
            ItemData {
                id: "item-1",
                title: "Item One",
                subtitle: "First item in collection one",
                body: "Body of item one.",
                sub_details: &[DET_1, DET_2],
            },
            ItemData {
                id: "item-2",
                title: "Item Two",
                subtitle: "Second item in collection one",
                body: "Body of item two.",
                sub_details: &[],
            },
        ],
    },
    CollectionData {
        id: "col-2",
        title: "Collection Two",
        subtitle: "Second bundled collection",
        items: &[ItemData {
            id: "item-3",
            title: "Item Three",
            subtitle: "First item in collection two",
            body: "Body of item three.",
            sub_details: &[DET_3],
        }],
    },
    CollectionData {
        id: "col-empty",
        title: "Empty Collection",
        subtitle: "Bundled empty collection",
        items: &[],
    },
];

fn json_string(value: &str) -> String {
    // Dataset values are static ASCII without quotes or backslashes.
    format!("\"{value}\"")
}

fn item_summary_json(item: &ItemData) -> String {
    format!(
        "{{\"id\":{},\"title\":{},\"subtitle\":{}}}",
        json_string(item.id),
        json_string(item.title),
        json_string(item.subtitle)
    )
}

fn response(request: &ApiRequest, status: u16, body: String) -> ApiResponse {
    ApiResponse {
        effect_id: request.effect_id.clone(),
        status,
        headers: Vec::new(),
        body: body.into_bytes(),
    }
}

fn not_found(request: &ApiRequest) -> ApiResponse {
    response(request, 404, "{\"error\":\"not found\"}".to_owned())
}

fn find_collection(id: &str) -> Option<&'static CollectionData> {
    COLLECTIONS.iter().find(|collection| collection.id == id)
}

fn find_item<'a>(collection: &'a CollectionData, id: &str) -> Option<&'a ItemData> {
    collection.items.iter().find(|item| item.id == id)
}

pub fn bundled_hierarchy_response(request: &ApiRequest) -> ApiResponse {
    if request.method != ApiMethod::Get {
        return not_found(request);
    }
    let segments: Vec<&str> = request.path.trim_start_matches('/').split('/').collect();
    match segments.as_slice() {
        ["collections"] => {
            let collections: Vec<String> = COLLECTIONS
                .iter()
                .map(|collection| {
                    format!(
                        "{{\"id\":{},\"title\":{},\"subtitle\":{},\"item_count\":{}}}",
                        json_string(collection.id),
                        json_string(collection.title),
                        json_string(collection.subtitle),
                        collection.items.len()
                    )
                })
                .collect();
            response(request, 200, format!("[{}]", collections.join(",")))
        }
        ["collections", collection_id] => {
            let Some(collection) = find_collection(collection_id) else {
                return not_found(request);
            };
            let items: Vec<String> = collection.items.iter().map(item_summary_json).collect();
            response(
                request,
                200,
                format!(
                    "{{\"collection_id\":{},\"title\":{},\"items\":[{}]}}",
                    json_string(collection.id),
                    json_string(collection.title),
                    items.join(",")
                ),
            )
        }
        ["collections", collection_id, "items", item_id] => {
            let Some(collection) = find_collection(collection_id) else {
                return not_found(request);
            };
            let Some(item) = find_item(collection, item_id) else {
                return not_found(request);
            };
            let sub_details: Vec<String> = item
                .sub_details
                .iter()
                .map(|detail| {
                    format!(
                        "{{\"id\":{},\"title\":{},\"summary\":{}}}",
                        json_string(detail.id),
                        json_string(detail.title),
                        json_string(detail.summary)
                    )
                })
                .collect();
            response(
                request,
                200,
                format!(
                    "{{\"collection_id\":{},\"item\":{{\"id\":{},\"title\":{},\"subtitle\":{},\"body\":{}}},\"sub_details\":[{}]}}",
                    json_string(collection.id),
                    json_string(item.id),
                    json_string(item.title),
                    json_string(item.subtitle),
                    json_string(item.body),
                    sub_details.join(",")
                ),
            )
        }
        [
            "collections",
            collection_id,
            "items",
            item_id,
            "details",
            detail_id,
        ] => {
            let Some(collection) = find_collection(collection_id) else {
                return not_found(request);
            };
            let Some(item) = find_item(collection, item_id) else {
                return not_found(request);
            };
            let Some(detail) = item
                .sub_details
                .iter()
                .find(|detail| detail.id == *detail_id)
            else {
                return not_found(request);
            };
            response(
                request,
                200,
                format!(
                    "{{\"collection_id\":{},\"item_id\":{},\"detail\":{{\"id\":{},\"title\":{},\"body\":{}}}}}",
                    json_string(collection.id),
                    json_string(item.id),
                    json_string(detail.id),
                    json_string(detail.title),
                    json_string(detail.body)
                ),
            )
        }
        _ => not_found(request),
    }
}
