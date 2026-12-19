use super::{card, document};

#[test]
fn a_real_looking_card_number_is_found_and_shown_by_its_last_four_digits() {
    for text in [
        "card 4539 1488 0343 6467",
        "pago com 5425-2334-3010-9903",
        "cartão: 4539148803436467",
    ] {
        let found = card(text).unwrap();
        assert_eq!(found.label, "card number", "{text}");
    }
    assert_eq!(card("4539 1488 0343 6467").unwrap().shown, "•••• 6467");
}

#[test]
fn test_cards_ids_and_bare_numbers_pass() {
    for text in [
        "4242 4242 4242 4242",
        "4000 0000 0000 3220",
        "card 4111111111111111",
        "use 5555 5555 5555 4444 in the sandbox",
        "card 378282246310005",
        "order 4539148803436467 shipped",
        "timestamp 1718123456789",
        "4539 1488 0343 6468",
    ] {
        assert!(card(text).is_none(), "{text}");
    }
}

#[test]
fn a_valid_cpf_or_social_security_number_is_found() {
    for text in [
        "CPF do cliente: 529.982.247-25",
        "o cpf é 52998224725",
        "SSN 123-45-6789 on file",
    ] {
        assert!(document(text).is_some(), "{text}");
    }
    assert_eq!(document("529.982.247-25").unwrap().shown, "***.***.***-25");
}

#[test]
fn invalid_or_unnamed_numbers_are_not_documents() {
    for text in [
        "111.111.111-11",
        "529.982.247-26",
        "telefone 52998224725",
        "SSN 000-12-3456",
        "build 123-45-6789",
        "v1.2.3-4",
    ] {
        assert!(document(text).is_none(), "{text}");
    }
}
