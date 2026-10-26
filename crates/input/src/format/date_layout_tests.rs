use super::*;

#[test]
fn legacy_field_orders_preserve_literal_percent_unicode_digits_and_whitespace() {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        for separator in ["", "%", "%%%%", "🦀", "、", " ", "\t", "--", "1"] {
            for (prefix, suffix) in [("", ""), ("%", "%"), ("🦀", "、"), ("1", "2")] {
                let fields = ["YYYY", "MM", "DD"];
                let values = ["2026", "01", "02"];
                let written = format!(
                    "{prefix}{}{separator}{}{separator}{}{suffix}",
                    fields[order[0]], fields[order[1]], fields[order[2]]
                );
                let text = format!(
                    "{prefix}{}{separator}{}{separator}{}{suffix}",
                    values[order[0]], values[order[1]], values[order[2]]
                );
                let layout = DateLayout::compile(written.clone()).unwrap();
                assert_eq!(layout.written(), written);
                assert_eq!(
                    layout.read(&text).unwrap(),
                    Day::ymd(2026, 1, 2).unwrap(),
                    "{written:?} {text:?}"
                );
            }
        }
    }
}

#[test]
fn legacy_shape_remains_stricter_than_native_strptime() {
    let layout = DateLayout::compile("YYYY-MM-DD".into()).unwrap();
    for text in [
        "26-01-02",
        "2026-1-02",
        "2026-01-2",
        "+2026-01-02",
        "-2026-01-02",
        "2026- 01-02",
        "2026-01- 02",
        "2026-٠١-02",
        "２０２６-01-02",
        "2026-01-02 ",
        "2026-01-02T00:00:00Z",
        "2026-02-30",
        "0000-01-02",
        "10000-01-02",
    ] {
        assert!(layout.read(text).is_err(), "accepted {text:?}");
    }
    let spaces = DateLayout::compile("YYYY MM DD".into()).unwrap();
    for text in ["20260102", "2026\t01 02", "2026  01 02", "2026 01\t02"] {
        assert!(spaces.read(text).is_err(), "accepted {text:?}");
    }
    assert_eq!(DateLayout::COMPACT.read("00010101").unwrap(), Day::MIN);
    assert_eq!(DateLayout::COMPACT.read("99991231").unwrap(), Day::MAX);
}

#[test]
fn layouts_validate_before_any_rows_and_native_syntax_is_explicit() {
    for written in [
        "",
        "YYYY-MM",
        "YYYY-MM-MM-DD",
        "YYYYYYYYMMDD",
        "YYYY-MMM-DD",
        "YYYY年MM月DD",
        "YYYY-é-MM-DD",
        "%Y-%m-%d",
        "strptime:",
    ] {
        let fields = BTreeMap::from([
            (
                "date".into(),
                format!("date {}", serde_json::to_string(written).unwrap()),
            ),
            ("amount".into(), "amount".into()),
        ]);
        assert!(
            StatementFormat::compile("empty", &fields).is_err(),
            "accepted {written:?}"
        );
    }
    let fields = BTreeMap::from([
        ("date".into(), "date \"%YYYY%MM%DD%\"".into()),
        ("amount".into(), "amount".into()),
    ]);
    let format = StatementFormat::compile("empty", &fields).unwrap();
    assert!(
        read_statement("date,amount\n", &format)
            .unwrap()
            .records
            .is_empty()
    );
    assert_eq!(
        read_statement("date,amount\n%2026%01%02%,1\n", &format)
            .unwrap()
            .records
            .get(0)
            .unwrap()
            .date,
        Day::ymd(2026, 1, 2).unwrap()
    );
}

#[test]
fn ofx_keeps_its_exact_clock_fraction_and_zone_suffix_contract() {
    for suffix in [
        "",
        "000000",
        "235959",
        "123000.0",
        "123000.123456789012345",
        "123000[-5:EST]",
        "123000.001[+14:00]",
        "000000[UTC]",
    ] {
        assert_eq!(
            DateLayout::COMPACT
                .read(&format!("20260102{suffix}"))
                .unwrap(),
            Day::ymd(2026, 1, 2).unwrap()
        );
    }
    for suffix in [
        "0",
        "12300",
        "240000",
        "126000",
        "123060",
        "123000.",
        "123000.Z",
        "123000[]",
        "123000[Europe/Paris]",
        "123000[UTC",
        "123000[UTC]x",
        "123000Z",
    ] {
        assert!(
            DateLayout::COMPACT
                .read(&format!("20260102{suffix}"))
                .is_err(),
            "accepted {suffix:?}"
        );
    }
    assert!(
        DateLayout::compile("YYYY-MM-DD".into())
            .unwrap()
            .read("2026-01-02123000")
            .is_err()
    );
}

#[test]
fn explicit_native_formats_keep_written_local_date_and_bounds() {
    for (written, text) in [
        ("strptime:%Y-%j", "2026-002"),
        ("strptime:%G-W%V-%u", "2026-W01-5"),
        ("strptime:%Y-%m-%dT%H:%M%:z", "2026-01-02T00:30+14:00"),
        ("strptime:%Y-%m-%dT%H:%M%:z", "2026-01-02T23:30-12:00"),
        ("strptime:%Y%%%m%%%d", "2026%01%02"),
    ] {
        let layout = DateLayout::compile(written.into()).unwrap();
        assert_eq!(layout.read(text).unwrap(), Day::ymd(2026, 1, 2).unwrap());
    }
    for text in ["0000-01-02", "-0001-01-02", "2026-02-30"] {
        assert!(
            DateLayout::compile("strptime:%Y-%m-%d".into())
                .unwrap()
                .read(text)
                .is_err()
        );
    }
}

#[test]
fn successful_compiled_layout_reads_allocate_no_temporary_strings() {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    struct Counter;
    thread_local! {
        static TRACK: Cell<bool> = const { Cell::new(false) };
        static CALLS: Cell<usize> = const { Cell::new(0) };
    }
    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if TRACK.try_with(Cell::get).unwrap_or(false) {
                CALLS.with(|count| count.set(count.get() + 1));
            }
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            if TRACK.try_with(Cell::get).unwrap_or(false) {
                CALLS.with(|count| count.set(count.get() + 1));
            }
            unsafe { System.realloc(ptr, layout, size) }
        }
    }
    #[global_allocator]
    static ALLOCATOR: Counter = Counter;
    let written = format!("{}YY%M%D{}", "%".repeat(64), "%".repeat(64));
    CALLS.with(|count| count.set(0));
    TRACK.with(|track| track.set(true));
    let _percent_heavy = DateLayout::compile(written).unwrap();
    TRACK.with(|track| track.set(false));
    assert_eq!(CALLS.with(Cell::get), 1, "one compiled-format allocation");
    let legacy = DateLayout::compile("%YYYY🦀MM%DD%".into()).unwrap();
    let native = DateLayout::compile("strptime:%Y-%m-%dT%H:%M%:z".into()).unwrap();
    let short = DateLayout::compile("%YY🦀M%D%".into()).unwrap();
    let expected_short = Day::ymd(2069, 3, 9).unwrap();
    let expected = Day::ymd(2026, 1, 2).unwrap();
    CALLS.with(|count| count.set(0));
    TRACK.with(|track| track.set(true));
    for _ in 0..1000 {
        assert_eq!(legacy.read("%2026🦀01%02%").unwrap(), expected);
        assert_eq!(short.read("%69🦀3%9%").unwrap(), expected_short);
        assert_eq!(
            DateLayout::COMPACT
                .read("20260102123000.000[-5:EST]")
                .unwrap(),
            expected
        );
        assert_eq!(native.read("2026-01-02T00:30+14:00").unwrap(), expected);
    }
    TRACK.with(|track| track.set(false));
    assert_eq!(CALLS.with(Cell::get), 0);
}

#[test]
fn short_and_variable_fields_cover_every_order_and_exact_literal_boundaries() {
    for (year, year_text) in [("YYYY", "2026"), ("YY", "26")] {
        for (month, months) in [("MM", &["03"][..]), ("M", &["3", "03"][..])] {
            for (day, days) in [("DD", &["09"][..]), ("D", &["9", "09"][..])] {
                for order in [
                    [0, 1, 2],
                    [0, 2, 1],
                    [1, 0, 2],
                    [1, 2, 0],
                    [2, 0, 1],
                    [2, 1, 0],
                ] {
                    for separator in ["/", "%", "🦀", " ", "\t"] {
                        let fields = [year, month, day];
                        let written = format!(
                            "%{}{separator}{}{separator}{}%",
                            fields[order[0]], fields[order[1]], fields[order[2]]
                        );
                        let layout = DateLayout::compile(written.clone()).unwrap();
                        for month_text in months {
                            for day_text in days {
                                let values = [year_text, *month_text, *day_text];
                                let text = format!(
                                    "%{}{separator}{}{separator}{}%",
                                    values[order[0]], values[order[1]], values[order[2]]
                                );
                                assert_eq!(
                                    layout.read(&text).unwrap(),
                                    Day::ymd(2026, 3, 9).unwrap(),
                                    "{written:?} {text:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    let fixed = DateLayout::compile("YYMMDD".into()).unwrap();
    assert_eq!(fixed.read("260309").unwrap(), Day::ymd(2026, 3, 9).unwrap());
    assert!(read_date("3/9/26", None).is_err());
}

#[test]
fn short_years_are_2000_through_2099_with_jiff_calendar_validation() {
    let layout = DateLayout::compile("MM/DD/YY".into()).unwrap();
    for year in 0..100 {
        for month in 1..=12 {
            for day in 1..=31 {
                let text = format!("{month:02}/{day:02}/{year:02}");
                assert_eq!(
                    layout.read(&text).ok(),
                    Day::ymd(2000 + year, month, day),
                    "{text}"
                );
            }
        }
    }
    for (text, year) in [
        ("01/02/00", 2000),
        ("01/02/68", 2068),
        ("01/02/69", 2069),
        ("01/02/99", 2099),
    ] {
        assert_eq!(layout.read(text).unwrap().year(), year);
    }
    assert_eq!(
        DateLayout::compile("strptime:%m/%d/%y".into())
            .unwrap()
            .read("01/02/69")
            .unwrap()
            .year(),
        1969
    );
}

#[test]
fn variable_controls_reject_adjacent_ambiguous_or_malformed_fields() {
    for written in [
        "MDYY",
        "MDDYY",
        "YYYYMD",
        "MYYYY/DD",
        "DYY-MM",
        "M/M/YY",
        "YYYY/YY/M/D",
        "Y/MM/DD",
        "YYY/MM/DD",
        "M1D/YY",
        "YY/M2D",
        "M١D/YY",
    ] {
        assert!(
            DateLayout::compile(written.into()).is_err(),
            "accepted {written:?}"
        );
    }
    let layout = DateLayout::compile("M/D/YY".into()).unwrap();
    for text in [
        "/9/26", "3//26", "3/9/6", "3/9/026", "003/9/26", "3/009/26", " 3/9/26", "+3/9/26",
        "3 /9/26", "3/9/26 ", "٣/9/26", "3/９/26", "0/9/26", "13/9/26", "3/32/26",
    ] {
        assert!(layout.read(text).is_err(), "accepted {text:?}");
    }
    let exact = DateLayout::compile("YY MM DD".into()).unwrap();
    for text in ["26 3 09", "26 03 9", "26\t03 09", "26  03 09", "260309"] {
        assert!(exact.read(text).is_err(), "accepted {text:?}");
    }
    assert_eq!(
        DateLayout::compile("YYYY1MM2DD".into())
            .unwrap()
            .read("2026103209")
            .unwrap(),
        Day::ymd(2026, 3, 9).unwrap()
    );
}

#[test]
fn failed_explicit_legacy_dates_suggest_only_a_valid_width_preserving_swap() {
    for (written, text, suggested) in [
        ("MM/DD/YYYY", "19/03/2026", "DD/MM/YYYY"),
        ("DD/MM/YYYY", "03/19/2026", "MM/DD/YYYY"),
        ("M/DD/YY", "19/03/69", "D/MM/YY"),
        ("DD/M/YY", "03/19/69", "MM/D/YY"),
        ("%MM🦀DD%YYYY", "%19🦀03%2026", "%DD🦀MM%YYYY"),
    ] {
        let layout = DateLayout::compile(written.into()).unwrap();
        let message = format!("{:#}", layout.read(text).unwrap_err());
        assert!(
            message.contains(text) && message.contains(suggested),
            "{message}"
        );
        assert_eq!(layout.swapped().unwrap().written(), suggested);
    }
    for (written, text) in [
        ("MM/DD/YYYY", "99/99/2026"),
        ("MM/DD/YYYY", "1/03/2026"),
        ("strptime:%m/%d/%Y", "19/03/2026"),
    ] {
        let message = format!(
            "{:#}",
            DateLayout::compile(written.into())
                .unwrap()
                .read(text)
                .unwrap_err()
        );
        assert!(!message.contains("alternative layout"), "{message}");
    }
    let message = format!("{:#}", read_date("2026-19-03", None).unwrap_err());
    assert!(!message.contains("alternative layout"), "{message}");
    let layout = DateLayout::compile("MM/DD/YYYY".into()).unwrap();
    assert_eq!(
        layout.read("03/09/2026").unwrap(),
        Day::ymd(2026, 3, 9).unwrap()
    );
    assert_eq!(layout.written(), "MM/DD/YYYY");
}
