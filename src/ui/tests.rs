use super::{
    filters::{Filter, Sort},
    strings::SharedString,
};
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
    assert_eq!(count(Filter::Available, on), 11);
    assert_eq!(count(Filter::Unavailable, on), PLUGINS.len() - 11);
}

#[test]
fn sizes_order_what_is_still_to_be_written() {
    let first = |sort: Sort| {
        let mut plugins = PLUGINS.iter().collect::<Vec<_>>();
        sort.order(&mut plugins);
        let lines = |plugin: &Plugin| (plugin.name, plugin.lines);
        (
            lines(plugins[0]),
            lines(plugins[1]),
            lines(plugins[plugins.len() - 1]),
        )
    };
    let (biggest, next, last) = first(Sort::Biggest);
    assert!(biggest.1 > next.1 && next.1 > Some(1000) && last.1.is_none());
    let (smallest, next, last) = first(Sort::Smallest);
    assert!(smallest.1.is_some() && smallest.1 <= next.1 && last.1.is_none());
    assert_eq!(first(Sort::Name).0.0, PLUGINS[0].name);
}

#[test]
fn native_string_layout_matches_the_static_variant() {
    let value = SharedString::new("Waveycord");
    assert_eq!(std::mem::size_of::<SharedString>(), 24);
    assert_eq!(value.tag, 0x18);
    assert_eq!(value.len, 9);
    assert_eq!(value.text, "Waveycord".as_ptr());
}

#[test]
fn short_strings_have_their_text_in_themselves() {
    for text in ["", "01:05", "30d 23h 0m 42s", "exactly twenty-three b."] {
        assert_eq!(unsafe { SharedString::short(text).read() }, text);
    }
    let cut = SharedString::short("a text that is longer than that");
    assert_eq!(unsafe { cut.read() }, "a text that is longer t");
}
