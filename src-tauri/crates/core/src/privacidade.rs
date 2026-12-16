//! Remoção de identificadores pessoais antes de enviar logs a serviços externos.

/// Esconde nicks identificados no registro de login, UUIDs e endereços IPv6.
pub fn limpar(texto: &str) -> String {
    let texto = esconder_nicks(texto);
    let texto = esconder_uuids(&texto);
    esconder_ipv6(&texto)
}

fn esconder_nicks(texto: &str) -> String {
    let marcador = "UUID of player ";
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find(marcador) {
        saida.push_str(&resto[..i + marcador.len()]);
        resto = &resto[i + marcador.len()..];
        if let Some(fim) = resto.find(" is ") {
            saida.push_str("<nick> is ");
            resto = &resto[fim + 4..];
        } else {
            saida.push_str(resto);
            return saida;
        }
    }
    saida.push_str(resto);
    esconder_usuario(&saida)
}

/// `Setting user: <nick>`, que o jogo escreve ao abrir.
fn esconder_usuario(texto: &str) -> String {
    let marcador = "Setting user: ";
    texto
        .split_inclusive('\n')
        .map(|l| match l.find(marcador) {
            Some(i) => format!("{}<nick>{}", &l[..i + marcador.len()], if l.ends_with('\n') { "\n" } else { "" }),
            None => l.to_string(),
        })
        .collect()
}

fn esconder_uuids(texto: &str) -> String {
    let bytes = texto.as_bytes();
    let mut saida = String::with_capacity(texto.len());
    let mut i = 0;
    let mut copiado = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_hexdigit() && (i == 0 || !bytes[i - 1].is_ascii_hexdigit()) {
            for com_hifen in [true, false] {
                let tamanho = if com_hifen { 36 } else { 32 };
                let fim = i + tamanho;
                let Some(candidato) = texto.get(i..fim) else { continue };
                if uuid::Uuid::parse_str(candidato).is_ok() && (fim == bytes.len() || !bytes[fim].is_ascii_hexdigit()) {
                    saida.push_str(&texto[copiado..i]);
                    saida.push_str("<uuid>");
                    copiado = fim;
                    i = fim;
                    break;
                }
            }
        }
        i += 1;
    }
    saida.push_str(&texto[copiado..]);
    saida
}

fn esconder_ipv6(texto: &str) -> String {
    texto.split_inclusive(char::is_whitespace).map(|parte| {
        let inicio = parte.find(|c: char| c.is_ascii_hexdigit() || c == ':').unwrap_or(parte.len());
        let fim = parte.rfind(|c: char| c.is_ascii_hexdigit() || c == ':' || c == '.').map_or(inicio, |i| (i + 1).max(inicio));
        let trecho = &parte[inicio..fim];
        let endereco = trecho.split_once(']').map_or(trecho, |(ip, _)| ip.trim_start_matches('['));
        if inicio < fim && endereco.contains(':') && endereco.parse::<std::net::Ipv6Addr>().is_ok() {
            format!("{}<ipv6>{}", &parte[..inicio], &parte[fim..])
        } else { parte.to_string() }
    }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn remove_nick_uuid_e_ipv6() {
        let limpo = limpar("UUID of player Steve is 123e4567-e89b-12d3-a456-426614174000; id=123e4567e89b12d3a456426614174000; host 2001:db8::1");
        assert!(!limpo.contains("Steve"));
        assert!(!limpo.contains("123e4567"));
        assert!(!limpo.contains("2001:db8"));
        assert!(limpo.contains("<nick> is <uuid>"));
        assert!(limpo.contains("<ipv6>"));
        assert_eq!(limpar("[main/INFO]: Setting user: Steve\n[main/INFO]: ok"), "[main/INFO]: Setting user: <nick>\n[main/INFO]: ok");
    }
}
