use super::{filters::Filter, strings::SharedString};
use crate::plugins::{PLUGINS, Plugin};
#[test]
fn filters_show_what_they_say() {
    let count = |filter: Filter, on: fn(&Plugin) -> bool| {
        let shown = PLUGINS
            .iter()
            .filter(|plugin| filter.shows(plugin, on(plugin)));
        shown.count()
    };
    let on = |plugin: &Plugin| plugin.required;
    assert_eq!(count(Filter::All, on), PLUGINS.len());
    assert_eq!(count(Filter::Enabled, on), 1);
    assert_eq!(count(Filter::Disabled, on), PLUGINS.len() - 1);
    assert_eq!(count(Filter::Available, on), 10);
}

#[test]
fn native_string_layout_matches_the_static_variant() {
    let value = SharedString::new("Waveycord");
    assert_eq!(std::mem::size_of::<SharedString>(), 24);
    assert_eq!(value.tag, 0x18);
    assert_eq!(value.len, 9);
    assert_eq!(value.text, "Waveycord".as_ptr());
}
