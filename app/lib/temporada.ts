// Enfeites por época do ano. Sem Nuxt nem Tauri, para testar direto.

/** Natal: de 1º/12 a 06/01, todo ano, pela data do computador. O mod usa o mesmo período (core.Temporada). */
export const ehNatal = (d = new Date()) => d.getMonth() === 11 || (d.getMonth() === 0 && d.getDate() <= 6)
