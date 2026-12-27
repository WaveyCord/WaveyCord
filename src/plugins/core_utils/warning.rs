//! What Discord's page of experiments starts with.

/// A card that warns: red, with a title and paragraphs.
pub(super) struct Warning {
    pub(super) title: &'static str,
    pub(super) paragraphs: &'static [&'static str],
}

pub(super) static WARNING: Warning = Warning {
    title: "Hold on!!",
    paragraphs: &[
        "Experiments are unreleased Discord features. They might not work, or even break your \
         client or get your account disabled.",
        "Only use experiments if you know what you're doing. WaveyCord is not responsible for any \
         damage caused by enabling experiments. If you don't know what an experiment does, ignore \
         it. Do not ask us what experiments do either, we probably don't know.",
        "No, you cannot use server-side features like checking the \"Send to Client\" box.",
    ],
};
