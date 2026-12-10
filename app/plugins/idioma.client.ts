// Ajusta o <html lang> ao idioma salvo assim que o app abre.
export default defineNuxtPlugin(() => {
  document.documentElement.lang = useIdioma().value === 'en' ? 'en' : 'pt-BR'
})
