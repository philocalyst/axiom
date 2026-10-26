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
        "YYYY-M-DD",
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
    let written = format!("{}YYYY%MM%DD{}", "%".repeat(64), "%".repeat(64));
    CALLS.with(|count| count.set(0));
    TRACK.with(|track| track.set(true));
    let _percent_heavy = DateLayout::compile(written).unwrap();
    TRACK.with(|track| track.set(false));
    assert_eq!(CALLS.with(Cell::get), 1, "one compiled-format allocation");
    let legacy = DateLayout::compile("%YYYY🦀MM%DD%".into()).unwrap();
    let native = DateLayout::compile("strptime:%Y-%m-%dT%H:%M%:z".into()).unwrap();
    let expected = Day::ymd(2026, 1, 2).unwrap();
    CALLS.with(|count| count.set(0));
    TRACK.with(|track| track.set(true));
    for _ in 0..1000 {
        assert_eq!(legacy.read("%2026🦀01%02%").unwrap(), expected);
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
