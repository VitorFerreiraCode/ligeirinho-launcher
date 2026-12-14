//! Validação de textos que vêm de fora e tabelas `(chave, valor)`.

/// Valor da tabela `(chave, valor)` cuja chave é `chave`.
pub(crate) fn por_chave<T: Copy>(pares: &[(&str, T)], chave: &str) -> Option<T> {
    pares.iter().find(|(k, _)| *k == chave).map(|(_, v)| *v)
}

/// Chave de `valor` na tabela `(chave, valor)`; vazia se ele não está lá.
pub(crate) fn chave_de<T: PartialEq>(pares: &[(&'static str, T)], valor: &T) -> &'static str {
    pares.iter().find(|(_, v)| v == valor).map_or("", |(k, _)| k)
}

/// Texto não vazio, de até `max` bytes, só com letras e números ASCII ou os `extras`.
pub(crate) fn texto_restrito(s: &str, max: usize, extras: &[char]) -> bool {
    !s.is_empty() && s.len() <= max && s.chars().all(|c| c.is_ascii_alphanumeric() || extras.contains(&c))
}

/// Texto seguro para virar parte de caminho (versão, coordenada Maven): só letras, números e `.-_+`,
/// sem `..`.
pub(crate) fn texto_seguro(s: &str) -> bool {
    texto_restrito(s, usize::MAX, &['.', '-', '_', '+']) && !s.contains("..")
}
