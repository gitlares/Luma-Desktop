#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Labels {
    pub title: String,
    pub preview: String,
    pub back: String,
    pub name: String,
    pub where_label: String,
    pub parent: String,
    pub folder: String,
    pub create: String,
    pub cancel: String,
    pub save: String,
    pub confirm: String,
    pub warning: String,
    pub error: String,
    pub untitled: String,
    pub printer: String,
    pub print: String,
    pub empty: String,
    pub busy: String,
    pub folder_name: String,
}
