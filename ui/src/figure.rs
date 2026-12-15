//! The casualty: one figure, drawn once, used on the card and full size in Body mode.
use crate::app::*;
use leptos::prelude::*;
use taccare_core::body::{Region, View};
use taccare_core::figure::{band, center, BACK, FRONT, HALF};

#[component]
pub fn Figure(view: View, #[prop(into)] on_pick: Callback<Region>) -> impl IntoView {
    let a = app();
    let shade = move |r: Region| {
        a.card.with(|c| {
            let hurt = c.wounds.iter().any(|w| w.region == r && w.view == view);
            let burnt = c.burns.iter().any(|(_, x, v)| *x == r && *v == view);
            let treated = c.procs.iter().any(|p| p.region == Some(r));
            format!("part{}{}{}", if hurt { " hurt" } else { "" }, if burnt { " burnt" } else { "" }, if treated { " treated" } else { "" })
        })
    };
    let part = move |r: Region, d: &'static str, flip: bool| {
        view! {
            <path class=move || shade(r) d=d transform=if flip { "translate(200 0) scale(-1 1)" } else { "" }
                role="button" tabindex="0" aria-label=r.label() data-region=r.label() on:click=move |_| on_pick.run(r)/>
        }
    };
    let center_parts = if view == View::Front { FRONT } else { BACK };
    let front = view == View::Front;
    view! {
        <svg class="figure" viewBox="22 2 156 372" role="group" aria-label=if front { "Body, front" } else { "Body, back" }>
            <defs>
                <linearGradient id="skin" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="374"><stop offset="0" class="skin-a"/><stop offset="1" class="skin-b"/></linearGradient>
                <pattern id="burn" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                    <rect width="5" height="5" class="burn-bg"/><rect width="2" height="5" class="burn-line"/>
                </pattern>
            </defs>
            {HALF.iter().map(|(r, l, d)| { let (a, b) = if front { (*r, *l) } else { (*l, *r) }; view! { {part(a, d, false)} {part(b, d, true)} } }).collect_view()}
            {center_parts.iter().map(|(r, d)| part(*r, d, false)).collect_view()}
            {front.then(|| view! {
                {part(Region::REye, "M84 40 C86 36 94 36 96 40 C94 44 86 44 84 40 Z", false)}
                {part(Region::LEye, "M84 40 C86 36 94 36 96 40 C94 44 86 44 84 40 Z", true)}
            })}
            {move || a.card.with(|c| {
                let mut seen: Vec<Region> = Vec::new();
                let marks = c.wounds.iter().filter(|w| w.view == view).map(|w| {
                    let n = seen.iter().filter(|r| **r == w.region).count() as f32;
                    seen.push(w.region);
                    let (x, y) = center(w.region, view);
                    let (x, y) = (x + (n % 2.0) * 9.0 - n.min(1.0) * 3.0, y + n * 8.0);
                    view! { <path class=if w.confirmed { "mark" } else { "mark unsure" } d=format!("M{} {}l11 11m0 -11l-11 11", x - 5.5, y - 5.5)/> }
                }).collect_view();
                let tq = c.tqs.iter().filter(|(_, t)| t.on()).map(|(l, _)| view! { <path class="tqband" d=band(*l, view)/> }).collect_view();
                let done = c.procs.iter().filter_map(|p| p.region.filter(|r| (r.tbsa().0 > 0.0 || *r == Region::Neck) == front || (r.tbsa().0 > 0.0 && r.tbsa().1 > 0.0 && front))).map(|r| {
                    let (x, y) = center(r, view);
                    view! { <path class="plus" d=format!("M{} {}v10m-5 -5h10", x + 9.0, y - 15.0)/> }
                }).collect_view();
                view! { {tq}{marks}{done} }
            })}
        </svg>
    }
}
