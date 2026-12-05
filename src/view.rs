//! Which occurrences the overview shows: hide passed, cancelled, sorting and the maximum count.

use crate::model::{Data, Occurrence, occurrences, time_key};
use chrono::{Datelike, NaiveDate};

/// The last date open-ended series are expanded to: the horizon setting (months ahead of today)
/// plus `extra_months` for calendars that show months further ahead.
pub fn horizon(data: &Data, today: NaiveDate, extra_months: u32) -> NaiveDate {
    let months = data.settings.horizon_months.max(1) + extra_months;
    let total = today.year() * 12 + today.month0() as i32 + months as i32 + 1;
    // The last day of that month.
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) as u32 + 1;
    NaiveDate::from_ymd_opt(y, m, 1).unwrap() - chrono::Duration::days(1)
}

/// Occurrences of the list view before the user's filter: sorted, passed ones and cancelled ones
/// removed according to the settings, cut to the maximum count.
pub fn visible_occurrences(data: &Data, today: NaiveDate) -> Vec<Occurrence> {
    let st = &data.settings;
    let mut v: Vec<Occurrence> = occurrences(&data.events, horizon(data, today, 0), today)
        .into_iter()
        .filter(|o| !(st.hide_passed && o.last_day() < today))
        .filter(|o| st.show_cancelled || !o.cancelled)
        .collect();
    v.sort_by(|a, b| {
        let ka = (a.start, time_key(&data.events[a.event].start));
        let kb = (b.start, time_key(&data.events[b.event].start));
        let ord = ka.cmp(&kb).then(a.event.cmp(&b.event));
        if st.sort_desc { ord.reverse() } else { ord }
    });
    if st.maxevents > 0 {
        v.truncate(st.maxevents as usize);
    }
    v
}
