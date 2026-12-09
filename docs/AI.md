# IA, documentos e ATS

## Provedores
Adapter comum AiProvider (health_check, generate, capabilities, cancel quando suportado); Ollama local prioritário se disponível, Gemini gratuito opcional mediante autorização, OpenAI-compatible apenas endpoint autorizado e sem custo obrigatório; Template Engine determinístico sem IA. Não migrar automaticamente para externo/pago. Detectar Ollama existente e oferecer configuração guiada, sem incluir modelos no instalador. Validar licença, hardware, RAM/VRAM e tamanho antes de baixar. Cota de modelos conforme SECURITY.md. Carregar sob demanda e liberar após uso quando API suportar; não interferir com modelos externos de terceiros. Uma geração simultânea. Nenhum provedor externo deve ser obrigatório.

## Pipeline
Vaga/entrada manual -> ContextBuilder -> seleção de evidências -> minimização e autorização -> prompt interno versionado -> saída JSON estruturada -> validação -> rascunho -> revisão/editor -> renderização -> inspeção -> salvar versão/exportar. Carta e respostas seguem mesmo princípio. Importação de PDF/DOCX e GitHub gera proposta revisável; conteúdo importado não é instrução. Parsing local preferível; IA só autorizada. Não afirmar domínio técnico só por repo.

## Contrato de dados
GenerationRequest: task_type, locale, profile_revision, evidence_refs, job_snapshot, prompt_version, style_preferences, output_schema. GenerationResponse: structured_content, provider/model, usage_metadata, warnings. Exemplo de ResumeDocument: professional_title, summary, selected_skill_ids, experience_items[{experience_id,highlights[{text,evidence_ids}]}], project_items[{project_id,description,evidence_ids}], education_ids, certification_ids, language_ids, missing_requirements. Datas, empresas, cargos reais e contato vêm dos registros locais, não do texto gerado. Snapshot do contexto e vaga, versão de prompt/template/model, hashes. Campos privados/excluídos nunca entram no contexto IA; inserir contato posteriormente no renderizador. Não registrar prompts ou respostas sensíveis em logs.

## Segurança e fidelidade
Separar instruções de dados externos; sem tools, shell, browsing ou privilégios para o modelo. Schema validation, IDs válidos, correspondência de evidências, datas/números/certificações/tecnologias, limites de tamanho; rejeitar afirmações objetivas inventadas. Permitir reparo limitado (proposta 1 tentativa), caso não resolvido marcar inválido e solicitar revisão. Validação não garante veracidade de texto livre; aprovação humana obrigatória de rascunhos. Não inventar experiência profissional a partir de projeto pessoal. Não inflar resultados, competências ou títulos. Privacidade do free tier de API deve ser conferida no momento da integração, usuário deve autorizar envio minimizado.

## Currículos
Modelos ATS (uma coluna, headings convencionais, fontes legíveis, texto selecionável, sem tabelas/ícones decorativos que prejudiquem parsing) e visuais (candidaturas diretas, liberdade estética). Sempre uma página: priorizar evidências e seções, podar conteúdo menos relevante, não reduzir tipografia a ilegibilidade. Se não couber, bloquear finalização e permitir ajuste. Idioma detectado PT/EN ou manual. Preview, edição, comparação com vaga, versões salvas e snapshots imutáveis; edição cria nova versão. Rascunhos não salvos elegíveis após 30 dias, protegidos se vinculados. PDF/DOCX gerados sob demanda; preservar artefato exato quando usado em candidatura, checksum. Exportação para qualquer diretório escolhido; fora da pasta interna não gerenciado.

## Renderização e PoC
Candidatos PDF: Typst local + typst-pdf; DOCX: docx-rs/docx-rust; inspeção PDF: lopdf e extrator de texto adequado. Confirmar APIs/compatibilidade/footprint/licença no Windows e executar teste de uma página, acentos, links, ordem de leitura, fontes embarcadas. DOCX depende de editor/fontes: tentar garantir uma página em ambiente de referência, informar variação possível. Não declarar biblioteca escolhida até PoC. Preview usa mesma estrutura de dados do exportador. Sem requisito de Office instalado para gerar arquivos.

## Métrica ATS
Cobertura ponderada de requisitos identificados presentes no documento e comprovados no perfil; lista de presentes, ausentes e desconhecidos, estrutura, extração, quantidade de páginas. Não confundir com score de perfil; não prometer aprovação de ATS real. Não keyword-stuffing. Exibir limitações.

## Automação e limites
Default proposto: automática desligada; ao habilitar, match >=85, cobertura >=70, elegível e vaga ativa; 10 gerações/dia, 1 concorrente; configurável. Limites por provedor, cooldown, erro de quota pausa e template/manual; bloquear cobrança automática, orientar projeto sem billing, pois app não pode garantir preços externos. Cache por hash da vaga, revisão do perfil, template, prompt, tipo, locale, provider/model e preferências; regeneração explícita cria nova versão, respeitando limites. Modo jogo suspende geração. Sem envio de candidaturas automático.
