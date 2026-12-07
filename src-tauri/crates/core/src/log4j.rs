//! Converte o log do jogo, que sai em XML do log4j (`<log4j:Event>`), em linhas de texto legíveis.

/// Recebe linha a linha e devolve as linhas de texto prontas (zero, uma ou várias).
#[derive(Debug, Default)]
pub struct Conversor {
    nivel: String,
    thread: String,
    /// Dentro de um `<![CDATA[` que ainda não fechou.
    cdata: Option<String>,
}

fn atributo(linha: &str, nome: &str) -> Option<String> {
    let ini = linha.find(&format!("{nome}=\""))? + nome.len() + 2;
    let fim = linha[ini..].find('"')? + ini;
    Some(linha[ini..fim].to_string())
}

impl Conversor {
    pub fn linha(&mut self, linha: &str) -> Vec<String> {
        let mut saida = Vec::new();
        if let Some(acumulado) = &mut self.cdata {
            match linha.find("]]>") {
                Some(fim) => {
                    acumulado.push('\n');
                    acumulado.push_str(&linha[..fim]);
                    let texto = self.cdata.take().unwrap_or_default();
                    saida.extend(self.formatar(&texto));
                }
                None => {
                    acumulado.push('\n');
                    acumulado.push_str(linha);
                }
            }
            return saida;
        }
        let t = linha.trim_start();
        if t.starts_with("<log4j:Event") {
            self.nivel = atributo(t, "level").unwrap_or_default();
            self.thread = atributo(t, "thread").unwrap_or_default();
        } else if t.starts_with("<log4j:Message>") || t.starts_with("<log4j:Throwable>") {
            if let Some(ini) = t.find("<![CDATA[") {
                let resto = &t[ini + 9..];
                match resto.find("]]>") {
                    Some(fim) => saida.extend(self.formatar(&resto[..fim])),
                    None => self.cdata = Some(resto.to_string()),
                }
            }
        } else if t.starts_with("</log4j:Event") || t.is_empty() {
        } else {
            // Saída que não é do log4j (natives, Java, OpenAL…) passa como está.
            saida.push(linha.to_string());
        }
        saida
    }

    fn formatar(&self, texto: &str) -> Vec<String> {
        let prefixo = match self.nivel.as_str() {
            "" => String::new(),
            n => format!("[{}/{}] ", self.thread, n),
        };
        texto.lines().enumerate().map(|(i, l)| if i == 0 { format!("{prefixo}{l}") } else { l.to_string() }).collect()
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn converte_eventos() {
        let mut c = super::Conversor::default();
        let mut out = Vec::new();
        for l in [
            r#"<log4j:Event logger="x" timestamp="1" level="INFO" thread="Client thread">"#,
            "  <log4j:Message><![CDATA[Setting user: Dev]]></log4j:Message>",
            "</log4j:Event>",
            r#"<log4j:Event logger="x" timestamp="2" level="ERROR" thread="Render">"#,
            "  <log4j:Throwable><![CDATA[java.lang.Exception: falhou",
            "\tat a.b.C(C.java:1)",
            "]]></log4j:Throwable>",
            "AL lib: ok",
        ] {
            out.extend(c.linha(l));
        }
        assert_eq!(out, vec!["[Client thread/INFO] Setting user: Dev", "[Render/ERROR] java.lang.Exception: falhou", "\tat a.b.C(C.java:1)", "AL lib: ok"]);
    }
}
