// Ligeirinho Launcher — GPL-3.0-only
// De onde vêm os arquivos dos cosméticos. No app (Tauri), o WebView não lê o servidor de
// cosméticos (sem CORS), então imagens e modelos passam pelo núcleo; as skins da Mojang
// (textures.minecraft.net) têm CORS e vão direto.

/** A imagem deve ser pedida ao núcleo (`cosmeticos_arquivo`)? */
export function imagemPeloNucleo(url: string, tauri: boolean): boolean {
  return tauri && /^https?:/.test(url) && !url.startsWith('https://textures.minecraft.net/')
}

/** O modelo JSON deve ser pedido ao núcleo? No app, sempre. */
export const modeloPeloNucleo = (tauri: boolean) => tauri
