use super::{parts, sounds};

fn plain(text: &str) -> String {
    sounds(text).replace(['ˈ', 'ˌ'], "")
}

#[test]
fn stress_follows_the_written_accent_or_the_ending() {
    assert_eq!(sounds("café"), "kafˈɛ");
    assert_eq!(sounds("falar"), "falˈar");
    assert_eq!(sounds("casa"), "kˈazæ");
    assert_eq!(sounds("caiu"), "kaˈiʊ");
}

#[test]
fn consonants_change_with_their_neighbours() {
    assert_eq!(plain("tia"), "ʧiæ");
    assert_eq!(plain("cidade"), "sidaʤy");
    assert_eq!(plain("carro"), "kaxʊ");
    assert_eq!(plain("guerra"), "ɡɛxæ");
    assert_eq!(plain("táxi"), "taksi");
}

#[test]
fn nasal_vowels_use_the_separate_tilde() {
    assert_eq!(plain("não"), "nɐ\u{303}ʊ\u{303}");
    assert!(!sounds("funções um põe").contains(['õ', 'ũ', 'ã']));
}

#[test]
fn a_final_s_joins_a_vowel_but_not_a_pause() {
    assert_eq!(plain("os amigos"), "ʊz æmiɡʊs");
    assert!(plain("amigos, eu").starts_with("æmiɡʊs,"));
}

fn same(written: &str, spoken: &str) {
    assert_eq!(sounds(written), sounds(spoken), "{written}");
}

#[test]
fn numbers_are_read_in_full() {
    same("1.532", "mil quinhentos e trinta e dois");
    same("1.100", "mil e cem");
    same("2.000.000", "dois milhões");
    same("3,05", "três vírgula zero cinco");
    same("15%", "quinze por cento");
    same("-5", "menos cinco");
    same("0.195.1", "zero ponto cento e noventa e cinco ponto um");
}

#[test]
fn money_is_read_in_reais() {
    same("R$ 1.250,00", "mil duzentos e cinquenta reais");
    same("R$ 1,01", "um real e um centavo");
    same("R$0,50", "cinquenta centavos");
    same("R$ 5 milhões", "cinco milhões de reais");
    same("R$ 3 mil", "três mil reais");
}

#[test]
fn dates_and_times_are_read_as_people_say_them() {
    same(
        "25/12/2026",
        "vinte e cinco de dezembro de dois mil e vinte e seis",
    );
    same("1/5", "primeiro de maio");
    same("14h30", "catorze e trinta");
    same("1:00", "uma hora");
    same("2ª", "segunda");
}

#[test]
fn counts_agree_with_the_noun() {
    same("2 semanas", "duas semanas");
    same("200 palavras", "duzentas palavras");
    same("2 dias", "dois dias");
    same("2 problemas", "dois problemas");
}

#[test]
fn acronyms_are_spelled_and_addresses_are_read() {
    same("HTTP", "agá tê tê pê");
    same("beta.com/ajuda", "beta ponto com barra ajuda");
}

#[test]
fn numbers_too_large_to_parse_do_not_break_reading() {
    for text in [
        "99999999999999999999999",
        "1/99/2",
        "25h99",
        "R$",
        "...",
        "º",
        "é",
    ] {
        sounds(text);
    }
}

#[test]
fn long_text_is_cut_at_sentences_then_commas_then_words() {
    let long = "Uma frase curta. Outra frase, um pouco mais comprida, com vírgulas.";
    for longest in [8, 20, 45, 400] {
        let parts = parts(long, longest);
        assert!(parts.iter().all(|part| part.chars().count() <= longest));
    }
    assert_eq!(parts(long, 400).len(), 1);
    assert!(parts(long, 45)[0].ends_with('.'));
    assert!(parts(" \n ... ", 400).is_empty());
}

#[test]
fn a_line_without_punctuation_ends_in_a_pause() {
    assert_eq!(
        sounds("um. dois.").replace(' ', ""),
        parts("um\ndois", 99)[0].replace(' ', "")
    );
}

#[test]
fn open_and_closed_vowels_follow_the_lists() {
    assert_eq!(plain("acesso"), "asɛsʊ");
    assert_eq!(plain("senhora"), "seɲɔɾæ");
    assert_eq!(plain("professora"), "profesoɾæ");
    assert_eq!(plain("novos"), "nɔvʊs");
    assert_eq!(plain("novo"), "novʊ");
}
