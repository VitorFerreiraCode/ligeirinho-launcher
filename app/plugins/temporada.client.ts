import { ehNatal } from '~/lib/temporada'

export default defineNuxtPlugin(() => {
  const epoca = useEpocaNatal()
  window.addEventListener('focus', () => { epoca.value = ehNatal() })
})
