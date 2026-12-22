import { describe, expect, it } from 'vitest'
import { type Diagnostico, desativavel, sugestao, titulo } from './crashDoctor'

// O `t` em português: só troca os {marcadores}.
const t = (pt: string, vars?: Record<string, string | number>) => pt.replace(/\{(\w+)\}/g, (_, k) => String(vars?.[k] ?? `{${k}}`))

const mod = (nome: string, arquivo: string | null = `${nome.toLowerCase()}.jar`, ativo = true) => ({ nome, id: nome.toLowerCase(), arquivo, versao: '1.0', ativo })
const diag = (d: Partial<Diagnostico>): Diagnostico => ({ problema: 'modComErro', confianca: 'alta', culpados: [], requisitos: [], java: null, evidencias: [], sugestao: '', ...d })

describe('Crash Doctor na tela', () => {
  it('monta a mesma sugestão do núcleo', () => {
    const faltando = diag({ problema: 'dependenciaFaltando', culpados: [mod('Iris'), mod('Sodium Extra')], requisitos: ['fabric-api'] })
    expect(sugestao(faltando, '1.20.1', t)).toBe('Instale fabric-api, que Iris e Sodium Extra precisam.')
    expect(sugestao({ ...faltando, culpados: [mod('Iris')] }, '1.20.1', t)).toBe('Instale fabric-api, que Iris precisa.')
    expect(sugestao(diag({ culpados: [mod('EntityCulling')] }), '1.20.1', t)).toBe('Desative EntityCulling e tente de novo. Se o jogo abrir, atualize EntityCulling ou avise o autor.')
    expect(sugestao(diag({ problema: 'versaoDoJogo', culpados: [mod('Iris')] }), '1.20.4', t)).toBe('Iris é de outra versão do Minecraft. Troque por uma versão para 1.20.4 ou desative.')
    expect(sugestao(diag({ problema: 'javaErrado', java: 21 }), '1.20.5', t)).toBe('Este jogo precisa do Java 21. Escolha o Java 21 nas configurações da instância.')
    expect(sugestao(diag({ problema: 'driverDeVideo', requisitos: ['AMD'] }), '1.20.1', t)).toBe('O driver de vídeo (AMD) falhou. Atualize o driver da placa de vídeo.')
    expect(sugestao(diag({ problema: 'incompativeis', culpados: [mod('A'), mod('B'), mod('C')] }), '1.20.1', t)).toBe('A, B e C não funcionam juntos. Remova um dos dois.')
    expect(titulo('duplicado', t)).toBe('Mod instalado duas vezes')
  })

  it('só oferece desativar o que dá para desativar', () => {
    expect(desativavel(mod('Iris'))).toBe(true)
    expect(desativavel(mod('Iris', 'iris.jar.disabled', false))).toBe(false)
    expect(desativavel(mod('Pixelmon', null))).toBe(false)
    expect(desativavel(mod('Ligeirinho', 'ligeirinho.jar'))).toBe(false)
  })
})
