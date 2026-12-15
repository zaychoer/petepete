//! 6 Preset Template Grup & Acara (PP-GRP-01).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct GroupTemplatePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub default_mode: &'static str, // "recurring" | "one_off"
    pub default_rounding_unit: i64,
    pub categories: &'static [&'static str],
}

pub const GROUP_TEMPLATES: &[GroupTemplatePreset] = &[
    GroupTemplatePreset {
        id: "futsal",
        label: "Futsal",
        default_mode: "recurring",
        default_rounding_unit: 1000,
        categories: &["Lapangan", "Wasit", "Minum", "Bola & Rompi", "Lainnya"],
    },
    GroupTemplatePreset {
        id: "badminton",
        label: "Badminton",
        default_mode: "recurring",
        default_rounding_unit: 1000,
        categories: &["Lapangan", "Kok (Shuttlecock)", "Minum", "Lainnya"],
    },
    GroupTemplatePreset {
        id: "padel",
        label: "Padel",
        default_mode: "recurring",
        default_rounding_unit: 1000,
        categories: &["Lapangan", "Bola Padel", "Sewa Raket", "Minum", "Lainnya"],
    },
    GroupTemplatePreset {
        id: "mini_soccer",
        label: "Mini Soccer",
        default_mode: "recurring",
        default_rounding_unit: 1000,
        categories: &["Lapangan", "Wasit", "Fotografer", "Minum", "Lainnya"],
    },
    GroupTemplatePreset {
        id: "liburan",
        label: "Liburan / Outing",
        default_mode: "one_off",
        default_rounding_unit: 1000,
        categories: &[
            "Penginapan / Vila",
            "Transportasi",
            "Logistik & Makan",
            "Perlengkapan",
            "Tiket & Aktivitas",
            "Lainnya",
        ],
    },
    GroupTemplatePreset {
        id: "umum",
        label: "Acara Umum",
        default_mode: "one_off",
        default_rounding_unit: 1000,
        categories: &[
            "Tempat",
            "Konsumsi",
            "Transportasi",
            "Perlengkapan",
            "Lainnya",
        ],
    },
];

pub fn find_template(id: &str) -> Option<&'static GroupTemplatePreset> {
    GROUP_TEMPLATES.iter().find(|t| t.id == id)
}
