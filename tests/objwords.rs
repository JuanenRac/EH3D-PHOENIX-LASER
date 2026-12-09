// =============================================================================
// EH3D-PHOENIX-LASER - tests/objwords.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The codes of the settings of single objects keep their English name and are explained in the eight languages. Texts written for the tests.

use eh3d_phoenix_laser::lang::{localize_note, Lang};
use eh3d_phoenix_laser::objects::{self, CODES};
use eh3d_phoenix_laser::objwords::{localize, meaning};

#[test]
fn every_code_is_explained_in_each_of_the_eight_languages() {
    for code in CODES {
        let english = meaning(code, Lang::En).unwrap();
        for lang in Lang::ALL {
            let said = meaning(code, lang).unwrap();
            assert!(!said.trim().is_empty(), "{code} {}", lang.code());
            if lang != Lang::En {
                assert_ne!(said, english, "{code} {}", lang.code());
            }
        }
    }
    assert!(meaning("PHOENIX-LASER-OBJ-NONE", Lang::Es).is_none());
}

#[test]
fn an_error_keeps_its_code_its_place_and_its_detail() {
    let e = objects::parse("[object a]\npower = 0\n").unwrap_err();
    let said = localize_note(&e, Lang::Es);
    assert!(
        said.starts_with("line 2: PHOENIX-LASER-OBJ-BAD-VALUE: un valor"),
        "{said}"
    );
    assert!(said.contains("(power is 0"), "{said}");
    assert_eq!(localize_note(&e, Lang::En), e);
}

#[test]
fn a_text_without_a_code_of_the_objects_is_left_alone() {
    assert!(localize("some other error", Lang::De).is_none());
    assert!(localize("PHOENIX-LASER-OBJ-NONE: x", Lang::De).is_none());
    assert!(localize(objects::CODE_SYNTAX, Lang::De).is_none());
}
