use super::*;

// Original M3 file artwork. Commands use the application's Lucide assets.
macro_rules! symbol {
    ($path:literal, $dark:literal, $light:literal) => {
        (concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path stroke="black" fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" d=""#,
            $path, r#""/></svg>"#
        ), $dark, $light)
    };
}

fn artwork(name: &str) -> (&'static str, u32, u32) {
    match name.rsplit('.').next().unwrap_or(name) {
        "luau" => symbol!(
            "M6 4L1 10L6 16M12 2L8 18M14 4L19 10L14 16",
            0x50ddff,
            0x006683
        ),
        "json" => symbol!(
            "M8 3Q5 3 5 6V7Q5 10 2 10Q5 10 5 13V14Q5 17 8 17M12 3Q15 3 15 6V7Q15 10 18 10Q15 10 15 13V14Q15 17 12 17",
            0xffcf63,
            0x845300
        ),
        "toml" => symbol!(
            "M5 2H2V18H5M15 2H18V18H15M6 6H14M10 6V15",
            0xff849d,
            0xa61e42
        ),
        "lock" => symbol!(
            "M6 9V6A4 4 0 0 1 14 6V9M3 9H17V19H3ZM10 13V15",
            0xc4a7ff,
            0x6635ad
        ),
        "yml" => symbol!("M3 3L10 11L17 3M10 11V18", 0x89ecac, 0x11643e),
        "gitignore" => symbol!("M10 1L19 10L10 19L1 10ZM4 4L16 16", 0xfca58d, 0x952b23),
        "gitattributes" => symbol!(
            "M10 1L19 10L10 19L1 10ZM6 5L10 9V14M10 9H14",
            0xff9862,
            0x9b3b0a
        ),
        "luaurc" => symbol!("M4 3H16V17H4ZM7 7V13H13", 0x8dbaff, 0x2457a5),
        "blender" => symbol!(
            "M2 6L10 2L18 6V14L10 18L2 14ZM2 6L10 10L18 6M10 10V18",
            0xffb779,
            0x884000
        ),
        "figma" => symbol!(
            "M3 2H17V14H3ZM7 18H13M10 14V18M6 10L9 7L13 11",
            0xff96df,
            0x922080
        ),
        _ => symbol!("M2 4H8L10 6H18V16H2ZM2 9H18", 0x66e0ce, 0x00665d),
    }
}

pub(super) fn icon(name: &str, cx: &App) -> impl IntoElement {
    let (data, dark, light) = artwork(name);
    svg()
        .data(data.as_bytes())
        .size(px(20.))
        .flex_none()
        .text_color(rgb(if cx.theme().is_dark() { dark } else { light }))
}

pub(super) fn label(name: &'static str, cx: &App) -> Div {
    div().h_flex().gap_1().child(icon(name, cx)).child(name)
}
