#[path = "../generated/aid/dtos.rs"]
pub mod generated_dtos;

pub fn serialize_create_request(title: &str, completed: bool) -> Result<String, serde_json::Error> {
    let request = generated_dtos::CreateCatalogItemRequest {
        title: title.to_owned(),
        completed,
    };
    serde_json::to_string(&request)
}

pub fn serialize_catalog_item(
    id: &str,
    title: &str,
    completed: bool,
) -> Result<String, serde_json::Error> {
    let item = generated_dtos::CatalogItem {
        id: id.to_owned(),
        title: title.to_owned(),
        completed,
    };
    serde_json::to_string(&item)
}

pub fn deserialize_list_response(
    body: &str,
) -> Result<generated_dtos::CatalogItemListResponse, serde_json::Error> {
    serde_json::from_str(body)
}

pub fn deserialize_catalog_item(
    body: &str,
) -> Result<generated_dtos::CatalogItem, serde_json::Error> {
    serde_json::from_str(body)
}
