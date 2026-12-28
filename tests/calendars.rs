mod common;

use calendarium::chrono::{Datelike, Weekday};
use calendarium::{easter_date, julian_to_gregorian, orthodox_easter_date, Calendar, Error};
use common::{date, sample_days};

#[test]
fn julian() {
    assert_eq!(julian_to_gregorian(2020, 12, 25).unwrap(), date(2021, 1, 7));
    assert_eq!(
        Calendar::Julian.from_gregorian(date(2021, 1, 7)).unwrap(),
        (2020, 12, 25)
    );
}

#[test]
fn hijri_anchors() {
    // match .NET HijriCalendar (tabular, adjustment 0)
    let to = |y, m, d| Calendar::Hijri.to_gregorian(y, m, d).unwrap();
    assert_eq!(to(1442, 1, 1), date(2020, 8, 20));
    assert_eq!(to(1442, 9, 1), date(2021, 4, 13)); // 1 Ramadan
    assert_eq!(to(1442, 10, 1), date(2021, 5, 13)); // Eid al-Fitr
    assert_eq!(Calendar::Hijri.year_of(date(2021, 2, 3)).unwrap(), 1442);
    assert_eq!(
        Calendar::UmAlQura.to_gregorian(1442, 10, 1).unwrap(),
        date(2021, 5, 13)
    );
}

#[test]
fn arithmetic_calendars_round_trip() {
    for calendar in [
        Calendar::Julian,
        Calendar::Hijri,
        Calendar::Hebrew,
        Calendar::Persian,
        Calendar::ThaiBuddhist,
    ] {
        for d in sample_days(61) {
            let (year, month, day) = calendar.from_gregorian(d).unwrap();
            assert!((1..=13).contains(&month) && (1..=31).contains(&day));
            assert_eq!(calendar.to_gregorian(year, month, day).unwrap(), d);
        }
    }
}

#[test]
fn hebrew_anchors() {
    let to = |y, m, d| Calendar::Hebrew.to_gregorian(y, m, d).unwrap();
    // 1 Tishri 5780 (Rosh Hashanah) = 30 September 2019
    assert_eq!(to(5780, 7, 1), date(2019, 9, 30));
    // 15 Nisan (Pesach I)
    assert_eq!(to(5781, 1, 15), date(2021, 3, 28));
    assert_eq!(to(5784, 1, 15), date(2024, 4, 23));
    assert_eq!(to(5785, 1, 15), date(2025, 4, 13));
    assert_eq!(
        Calendar::Hebrew.from_gregorian(date(2024, 4, 23)).unwrap(),
        (5784, 1, 15)
    );
}

#[test]
fn persian_anchor() {
    let calendar = Calendar::Persian;
    assert_eq!(
        calendar.to_gregorian(1400, 1, 1).unwrap(),
        date(2021, 3, 21)
    );
    assert_eq!(
        calendar.from_gregorian(date(2021, 3, 21)).unwrap(),
        (1400, 1, 1)
    );
}

#[test]
fn offset_calendars() {
    let thai = Calendar::ThaiBuddhist;
    assert_eq!(thai.to_gregorian(2563, 4, 6).unwrap(), date(2020, 4, 6));
    assert_eq!(thai.year_of(date(2020, 2, 3)).unwrap(), 2563);
    assert_eq!(
        Calendar::Taiwan.to_gregorian(109, 10, 10).unwrap(),
        date(2020, 10, 10)
    );
}

#[test]
fn names() {
    assert_eq!("Default".parse::<Calendar>().unwrap(), Calendar::Gregorian);
    assert_eq!("".parse::<Calendar>().unwrap(), Calendar::Gregorian);
    assert_eq!("umalqura".parse::<Calendar>().unwrap(), Calendar::UmAlQura);
    assert!(matches!(
        "Japanese".parse::<Calendar>(),
        Err(Error::UnsupportedCalendar(_))
    ));
    assert!(matches!(
        "Klingon".parse::<Calendar>(),
        Err(Error::UnknownCalendar(_))
    ));
}

#[test]
fn invalid_dates_are_errors() {
    assert_eq!(
        Calendar::Gregorian.to_gregorian(2024, 2, 29).unwrap(),
        date(2024, 2, 29)
    );
    assert!(Calendar::Gregorian.to_gregorian(2023, 2, 29).is_err());
    assert!(Calendar::Gregorian.to_gregorian(10000, 1, 1).is_err());
    assert!(Calendar::Chinese.to_gregorian(i32::MAX, 1, 1).is_err());
}

#[test]
fn easter_anchors() {
    for (year, month, day) in [
        (2019, 4, 21),
        (2020, 4, 12),
        (2021, 4, 4),
        (2022, 4, 17),
        (2024, 3, 31),
        (2025, 4, 20),
        (2038, 4, 25), // latest possible Easter
    ] {
        assert_eq!(easter_date(year).unwrap(), date(year, month, day));
    }
}

#[test]
fn orthodox_easter_anchors() {
    for (year, month, day) in [
        (2019, 4, 28),
        (2020, 4, 19),
        (2021, 5, 2),
        (2024, 5, 5),
        (2025, 4, 20), // same day as western
    ] {
        assert_eq!(orthodox_easter_date(year).unwrap(), date(year, month, day));
    }
}

#[test]
fn easter_is_always_a_sunday() {
    for year in 1990..2050 {
        assert_eq!(easter_date(year).unwrap().weekday(), Weekday::Sun);
        assert_eq!(orthodox_easter_date(year).unwrap().weekday(), Weekday::Sun);
    }
}
