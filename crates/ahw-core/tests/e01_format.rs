//! G5a T1: time zone and date formatting (E-01, E-02, E-03, E-28).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md`.

use ahw_core::format::{DateFormat, Display, day_start, fmt_clock, fmt_date, fmt_datetime};
use ahw_core::settings::Settings;

const DAY_MS: u64 = 86_400_000;
/// 2026-12-13 00:00:00 UTC.
const DEC13: u64 = 1_797_120_000_000;
/// 2026-12-13 23:30:00 UTC.
const DEC13_2330: u64 = 1_797_204_600_000;

fn at(offset_min: i32, date: DateFormat) -> Display {
    Display { offset_min, date }
}

#[test]
fn e01_clock_follows_the_offset() {
    assert_eq!(fmt_clock(3_723_000, &at(0, DateFormat::Dmy)), "01:02:03");
    assert_eq!(fmt_clock(3_723_000, &at(540, DateFormat::Dmy)), "10:02:03");
    // Negative offset crosses into the previous day.
    assert_eq!(fmt_clock(3_723_000, &at(-300, DateFormat::Dmy)), "20:02:03");
    assert_eq!(
        fmt_date(3_723_000, &at(-300, DateFormat::Ymd)),
        "1969/12/31"
    );
}

#[test]
fn e02_date_formats_and_day_rollover() {
    assert_eq!(fmt_date(DEC13, &at(0, DateFormat::Dmy)), "13/12/2026");
    assert_eq!(fmt_date(DEC13, &at(0, DateFormat::Ymd)), "2026/12/13");
    // 23:30 UTC at +07:00 is already the next day.
    assert_eq!(
        fmt_date(DEC13_2330, &at(420, DateFormat::Dmy)),
        "14/12/2026"
    );
    assert_eq!(fmt_date(DEC13_2330, &at(0, DateFormat::Dmy)), "13/12/2026");
    assert_eq!(
        fmt_datetime(DEC13_2330, &at(420, DateFormat::Dmy)),
        "14/12/2026 06:30:00"
    );
}

#[test]
fn e03_day_start_is_local_midnight() {
    let t = DEC13 + 12 * 3_600_000;
    let utc = day_start(t, &at(0, DateFormat::Dmy));
    let plus7 = day_start(t, &at(420, DateFormat::Dmy));
    assert_eq!(utc, DEC13);
    assert_eq!(plus7, DEC13 - 7 * 3_600_000);
    assert_ne!(utc, plus7);
    for off in [0, 420, -300, -720, 840] {
        let s = day_start(t, &at(off, DateFormat::Dmy));
        assert!(s <= t, "offset {off}");
        assert!(t - s < DAY_MS, "offset {off}");
        assert_eq!(fmt_clock(s, &at(off, DateFormat::Dmy)), "00:00:00");
    }
}

#[test]
fn e28_machine_offset_only_when_setting_is_null() {
    let auto = Settings::default();
    assert_eq!(Display::from_settings(&auto, || 420).offset_min, 420);
    let fixed = Settings {
        utc_offset_min: Some(-720),
        ..Settings::default()
    };
    assert_eq!(Display::from_settings(&fixed, || 420).offset_min, -720);
    let max = Settings {
        utc_offset_min: Some(840),
        ..Settings::default()
    };
    assert_eq!(Display::from_settings(&max, || 0).offset_min, 840);
    let ymd = Settings {
        date_format: DateFormat::Ymd,
        ..Settings::default()
    };
    assert_eq!(Display::from_settings(&ymd, || 0).date, DateFormat::Ymd);
}
