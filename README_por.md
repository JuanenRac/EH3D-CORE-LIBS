<!-- =============================================================================
EH3D-CORE-LIBS
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_BANNER.svg" alt="EH3D-CORE-LIBS banner" width="100%">
</p>

# 📖 EH3D-CORE-LIBS

<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | 🇵🇹 <b>Português</b></p>

### Os leitores da EH3D Fabrication Suite: Gerber RS-274X, ficheiros de furação Excellon e G-code, tolerantes a ficheiros danificados

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.6-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Verificação de honestidade - o que funciona hoje:** três bibliotecas Rust sem dependências que leem camadas Gerber (RS-274X), ficheiros de furação Excellon e G-code (um intérprete modal dos dialetos GRBL, Marlin e PlanetCNC). 790 testes correm num computador, incluindo entradas danificadas e hostis. Mais duas bibliotecas escrevem ficheiros Gerber X2 e Excellon sem datas nem versões, pelo que o mesmo conteúdo dá sempre os mesmos bytes; são testadas escrevendo e lendo de volta com os leitores, e nenhum visualizador nem máquina abriu ainda os seus ficheiros. Os leitores nunca entram em pânico e comunicam o que não conseguiram entender como diagnósticos com número de linha. Não desenham nada, não calculam nenhuma trajetória e não foram experimentados numa coleção de ficheiros de produção reais; onze programas da suite usam-nos (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM) e nada aqui foi executado numa máquina.

---

> **Estado de segurança (safety) e de segurança informática:** estas bibliotecas não são um sistema de segurança (safety). Leem ficheiros que outras pessoas podem enviar e são testadas com entradas danificadas e hostis, mas um programa lido **não** é um programa verificado: nada aqui decide se um G-code é seguro para executar numa máquina, e nenhuma máquina foi controlada com elas.

## 📋 Num relance

| | |
|---|---|
| Versão | `0.2.6` |
| Maturidade | Funcional |
| Testes | 790 |
| Tecnologias | Rust |
| Em hardware real | Não se aplica: leitores de ficheiros, nada aqui fala com uma máquina |

**Ir para:** [Visão geral](#-visão-geral) · [Arquitetura](#-arquitetura) · [Início rápido](#-início-rápido) · [Testes](#-testes) · [Estrutura](#-estrutura-do-repositório) · [Relacionados](#-projetos-relacionados)

## 🚦 Estado do projeto

Cada linha é uma parte deste repositório e a luz diz até onde chega hoje. É escrita com o que o repositório consegue demonstrar (testes, compilações, execuções), não com o que está previsto.

🟢 Feito e verificado · 🟡 Funciona, com limites conhecidos · 🟠 Feito a meio ou ainda por verificar · 🔴 Por fazer ou a não funcionar

| Área | Estado | O que significa aqui |
|---|---|---|
| Leitor Gerber | 🟡 | RS-274X: leem-se unidades, formato das coordenadas, aberturas, macros, regiões e comandos de desenho; até agora só ficheiros de teste, não uma coleção de ficheiros de produção reais. |
| Leitor Excellon | 🟡 | Leem-se ferramentas, furos, ranhuras e percursos simples em métrico ou polegadas; até agora só ficheiros de teste. |
| Leitor de G-code | 🟡 | Um intérprete modal dos dialetos GRBL, Marlin e PlanetCNC dá milímetros absolutos, arcos incluídos; a compensação do raio é seguida com uma tabela de ferramentas de quem chama (`interpret_compensated`) e comunicada como não suportada sem ela; os ciclos fixos além dos de furação são comunicados como não suportados. |
| Testes | 🟡 | Passam 790 testes (`cargo test`): 132 de Gerber, 84 de Excellon, 149 de G-code e 60 do crate partilhado, 30 da geometria raster, 103 das formas e da geometria 2D, 115 do CAM puro, 21 do escritor de Gerber e 26 do escritor de Excellon, 35 dos leitores de modelos 3D, 23 do leitor de HP-GL, 9 nos pós-processadores, com entradas danificadas e hostis e um corpus de ficheiros sintéticos. |
| Segurança | 🟡 | Feitos para ficheiros enviados por outras pessoas: nada entra em pânico, nenhum valor é adivinhado e os problemas voltam como diagnósticos com número de linha; sem revisão independente, e nada aqui julga se um G-code é seguro de executar. |
| Geometria e HP-GL | 🟡 | A geometria 2D (booleanas de regiões com furos, offsets, linhas grossas, simplificação, recuperação de arcos) está construída e testada com formas aleatórias de semente fixa; o leitor de HP-GL e Bungard está construído e comparado com o leitor do EH3D-COMMON nos mesmos traçados. |
| Uso por outros programas | 🟡 | Onze programas da suite dependem dos leitores (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM). |
| Hardware real | 🟡 | Não se aplica: leitores de ficheiros, nada aqui fala com uma máquina. |
| Documentação | 🟡 | README em oito idiomas e `docs/READERS.md`, que diz o que cada leitor promete e o que não faz; `docs/UNIFICATION.md` é o plano para acabar com os dois pares de leitores da suite, que não foi aplicado: os dois pares ficam e dois testes diferenciais mantêm-nos de acordo. |

## 🎯 Visão geral

* O **leitor Gerber** (`eh3d-parser-gerber`, RS-274X): unidades, o formato das coordenadas com a sua supressão de zeros, aberturas (círculo, retângulo, obround, polígono) e macros, regiões, passo e repetição e os comandos de desenho. Uma coordenada mais larga do que o seu formato é recusada em vez de adivinhada.
* O **leitor Excellon** (`eh3d-parser-excellon`): ferramentas com diâmetro, avanço e velocidade, furos, ranhuras (`G85`) e percursos simples, em métrico ou polegadas, com supressão de zeros à frente ou no fim. Um ficheiro que não declara o formato ou os zeros é lido com os habituais e assinalado com um aviso (`format-assumed`, `zeros-assumed`) que um programa pode transformar em erro.
* O **leitor e intérprete de G-code** (`eh3d-parser-gcode`): palavras, comentários, números de linha e somas de verificação Marlin, e o estado modal de um controlador (unidades, modo de distância, avanço, fuso, ferramenta). Cada movimento sai em milímetros absolutos, arcos incluídos, com o comprimento do corte, o comprimento dos rápidos e a caixa envolvente do programa. Os ciclos de furação G81, G82 e G83 só são seguidos como os movimentos que representam quando o programa o pede (`interpret_with_cycles`). G73, G84, G85, G86 e G89 só são seguidos com `interpret_with_more_cycles`. A compensação do raio da ferramenta (G41 à esquerda, G42 à direita) é seguida com `interpret_compensated`: o raio é o da palavra `D` na tabela de ferramentas de quem chama, e um programa sem ele, ou que não possa ser seguido por inteiro, não dá nenhum percurso.
* A **geometria raster** (`eh3d-raster`): unidades de comprimento (`8mil`, `0.01in`, `0.2mm`), a distância euclidiana exata de cada célula de uma grelha à célula ocupada mais próxima, e as linhas onde essa distância tem um valor dado, simplificadas e orientadas.
* As **formas de uma camada** (`eh3d-geometry`): discos, retângulos, oblongos, pistas e regiões em milímetros com y para cima, a caixa que contém um conjunto delas, e a conversão de camadas Gerber e ficheiros de furação Excellon nelas, com uma nota por tudo o que não é desenhado.
* O **CAM puro** (`eh3d-cam`): o cobre desenhado numa grelha, passagens de isolamento com as verificações de folgas que a ferramenta não consegue cortar, passagens forçadas e de preenchimento, verificações de tolerância e de regras de projeto, a ordem e o encurtamento dos caminhos, o alinhamento por fiduciais, transformações da placa, aberturas da máscara de soldadura e Gerber antigo. Não lê ficheiros do disco nem escreve G-code.
* **Diagnósticos em vez de falhas:** cada leitor devolve linhas com uma gravidade (informação, aviso, erro) e o número da linha do ficheiro, e continua a ler.
* A **geometria 2D** (`eh3d-geometry`, sem dependências): regiões com furos, área, centroide e orientação, união, interseção, diferença e ou exclusivo, offsets com tolerância, linhas grossas, a simplificação de Douglas e Peucker e a recuperação de arcos a partir de cadeias de segmentos curtos.
* Os **modelos 3D de componentes** (`eh3d-model3d`, sem dependências): VRML 2.0 (`.wrl`) e STEP, incluindo montagens com as suas posições e cores, como triângulos coloridos em nanómetros inteiros, com limites de tamanho, profundidade e número de elementos. Experimentado só com ficheiros escritos para os testes e não comparado com nenhum programa de CAD.
* O **leitor de traçados HP-GL e Bungard** (`eh3d-parser-hpgl`): canetas, caneta levantada e baixada, coordenadas absolutas e relativas, arcos e círculos cortados em cordas e a escala das unidades do utilizador, como trajetos em unidades do plotter (0,025 mm). Um campo que não é um número, uma coordenada sem o seu par, um comando que altera o corte e uma escala que não é aplicada como está escrita são avisados com a sua linha. Comparado trajeto a trajeto com o leitor do EH3D-COMMON que o ROUTEPRO e o BUNGARD-GUI usavam antes; o ROUTEPRO, o BUNGARD-GUI (através do ROUTEPRO) e o ISOCAM leem agora os traçados com este.
* Os **percursos e pós-processadores** (`eh3d-post`): uma lista de operações independente da máquina e regras de G-code escritas como linhas `chave = valor`, nunca como scripts. O GRBL, o LinuxCNC e o Marlin vêm incluídos; uma operação sem regra, um valor não finito, um arco que não fecha ou uma linha demasiado longa para o controlador recusam o programa inteiro.

## 🧩 Papel no EH3D

O EH3D-CORE-LIBS transforma ficheiros em dados para os programas da suite (CAM de isolamento, furação, contorno, laser e stencil, e os visualizadores). Não tem ecrã nem controlo de máquina. Está previsto usar os tipos do EH3D-COMMON; hoje os três leitores são autónomos, e o EH3D-DRILLPRO ainda tem o seu próprio leitor Excellon.

## 🏛️ Arquitetura

<p align="center">
  <img src="images/architecture.svg" alt="Arquitetura de EH3D-CORE-LIBS: quem o usa, o que contém e de que depende" width="100%">
</p>

Como as partes deste repositório se encaixam: quem o usa, o que contém e de que depende. A imagem é desenhada a partir de `docs/architecture.json` e verificada com o código.

## 🖼️ Capturas de ecrã

<p align="center">
  <img src="images/screens/core-libs-01-tests.png" alt="Uma execução completa dos testes do espaço de trabalho, por ficheiro de testes" width="100%">
</p>

<p align="center"><em>Uma execução completa de `cargo test --workspace`: 744 testes dos leitores, dos escritores, da geometria raster e das formas e do CAM puro, por ficheiro de testes; todos passam.</em></p>

## ✨ Funcionalidades

* **Zero dependências:** todos os crates usam apenas a biblioteca padrão do Rust.
* **Nunca entra em pânico:** os testes dão a cada leitor ficheiros vazios, lixo binário, números enormes, comentários por fechar, linhas com milhares de carateres e todos os prefixos de um ficheiro válido.
* **Sem adivinhar:** um valor que não cabe no seu formato declarado é recusado como diagnóstico, não arredondado para algo que parece certo.
* **Cada comando conhece a sua linha:** as operações Gerber, os furos Excellon e os blocos G-code levam a linha do ficheiro de onde vêm.
* **Arcos bem feitos:** o intérprete de G-code trata arcos com `I`/`J` ou com `R`, círculos completos, centros de arco absolutos, e comunica um arco que não pode existir desenhando-o reto.
* **Honesto sobre o que salta:** as funções não suportadas (ciclos fixos, compensação do raio sem tabela de ferramentas) são erros e o bloco não move nada; um comando `$` do GRBL que não seja uma pergunta, uma palavra escrita duas vezes, `G108`/`G95`, blocos depois do fim e tudo o que fique de fora numa linha são erros, e a leitura segue a do GRBL (`S1 000` é `S1000`).
* **Pequenas coisas de que leitores e escritores precisavam:** um furo de uma ferramenta sem definir não se guarda com diâmetro 0, `parse_with_units` lê um ficheiro de furação com as unidades dadas por quem chama, `interpret_with` lê `M3 S0` como laser desligado quando se pede, o módulo `emit` escreve um número e o cabeçalho padrão de um ficheiro G-code de uma só maneira, `resolution_warning` avisa de uma grelha demasiado grossa para a ferramenta e `Scene::is_lossy` diz que algo de um ficheiro não está na cena.

## 🔒 Segurança e proteção

Os leitores aceitam texto de qualquer pessoa, por isso o desenho pressupõe ficheiros descuidados ou hostis. Cada linha tem testes.

| Ameaça | Defesa |
|---|---|
| Um ficheiro danificado, truncado ou binário | sem pânico: cada leitor devolve um resultado para qualquer texto; os testes cortam um ficheiro válido em cada posição e dão-lhe lixo |
| Um número demasiado largo para o seu formato declarado, ou um valor absurdo | recusado com um diagnóstico `Error`, nunca arredondado nem truncado para algo plausível |
| Uma única linha de comprimento enorme | o leitor de G-code corta uma linha aos 512 carateres (`MAX_LINE_CHARS`) e di-lo |
| Uma função de G-code que o intérprete não modela (ciclos fixos, compensação do raio sem tabela de ferramentas) | um diagnóstico `Error`, e o bloco não move nada, pelo que um programa nunca é mal lido em silêncio |
| Uma linha Marlin corrompida | a soma de verificação é verificada e uma errada é comunicada |
| Um arco que não pode existir (o raio é menor do que metade da corda) | comunicado e desenhado reto |
| Uso inseguro de memória | os leitores são Rust seguro sem dependências a auditar |

**O que não é defendido:** um programa lido sem problemas não é um programa verificado. Nada aqui verifica limites de uma máquina, comprimentos de ferramenta ou colisões, e os leitores não tiveram revisão independente. Comunique uma vulnerabilidade em privado (ver [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

| Crate | Pontos de entrada | Resultado |
|---|---|---|
| `eh3d-parser-gerber` | `parse(text)`, `decode_coordinate(text, format)` | `GerberFile`: unidades, formato, aberturas, macros, atributos, `commands`, `ended`, `diagnostics` |
| `eh3d-parser-excellon` | `parse(text)`, `decode_coordinate(...)` | `ExcellonFile`: unidades, supressão de zeros, `tools`, `drills`, `slots`, `routes`, `ended`, `diagnostics` |
| `eh3d-parser-gcode` | `parse(text, dialect)`, depois `interpret(&program)` | `Program` (blocos) e `Trace` (segmentos em milímetros, caixa envolvente, comprimentos de corte e de rápidos) |
| `eh3d-parser-hpgl` | `parse(text)`, `parse_bytes(bytes)` | `Plot`: `paths` (caneta e pontos em unidades do plotter), `ignored`, `diagnostics` |
| `eh3d-post` | `post(&toolpath, &PostRules::grbl())`, `PostRules::parse(text)` | texto G-code, ou um `PostError` com um código estável |
| `eh3d-raster` | `parse_length(text, bare_unit)`, `distance_mm(on, w, h, res)`, depois `loops(&grid, level)` | `Unit`, distâncias em milímetros por célula e caminhos fechados (`Loop`) em milímetros |
| `eh3d-geometry` | `from_gerber(&file)`, `from_excellon(&file)`, depois `scene.bounds()` | `Scene` (`Shape` e notas) e `Bounds` em milímetros |
| `eh3d-cam` | `from_scene(&scene, margin, res)`, depois `plan(&scene, &plan)` e `close_pieces(...)` | `Bitmap`, `Pass` (caminhos fechados e abertos em milímetros), `Hole` e os resultados das verificações |

Os três partilham `Diagnostic { line, severity, code, message }` com `Severity` `Info`, `Warning` ou `Error`, e `is_clean()` para perguntar se foi encontrado algum `Error`. Não há programa de linha de comandos, nem acesso à rede, nem acesso a ficheiros: quem chama passa o texto e recebe os dados. Cada aviso tem um `code` estável (listado em `docs/DIAGNOSTICS.md`) para filtrar por tipo e não por texto. `parse_bytes` lê um ficheiro a partir dos seus bytes com um limite de tamanho (256 MiB) e lê como Latin-1, com um aviso, o texto que não é UTF-8. Um ficheiro Gerber que não declara nenhuma unidade é rejeitado com o erro `units-undeclared`; um ficheiro Excellon sem unidades é lido em milímetros, com o aviso `units-missing`. Os tipos partilhados vivem no crate interno `eh3d-parser-common`, que os leitores reexportam.

## ⚙️ Configuração

Os leitores não têm ficheiro de configuração. O que quem chama escolhe e os limites fixos são estes:

| Valor | Intervalo | Onde |
|---|---|---|
| Dialeto de G-code | `Grbl`, `Marlin` ou `PlanetCnc` | o segundo argumento de `parse` |
| Comprimento de uma linha de G-code | até 512 carateres; o resto é cortado e comunicado | `MAX_LINE_CHARS` em `crates/eh3d-parser-gcode/src/lib.rs` |
| Unidades | tomadas do ficheiro (`MO` em Gerber, `METRIC` ou `INCH` em Excellon, `G20`/`G21` em G-code); a saída de G-code é sempre em milímetros | os leitores |
| Formato das coordenadas | tomado do ficheiro (`FS` em Gerber, `FILE_FORMAT=i:d` ou o cabeçalho em Excellon); um valor mais largo é um erro | os leitores |
| Supressão de zeros | à frente ou no fim, como o ficheiro disser | os leitores |

## 🚀 Início rápido

Precisa de uma toolchain Rust estável (1.88 ou mais recente).

```rust
use eh3d_parser_gcode::{interpret, parse, Dialect};

fn main() {
    let program = parse("G21\nG90\nG1 X10 Y0 F300\nM2\n", Dialect::Grbl);
    let trace = interpret(&program);
    println!("{} mm of cut, clean: {}", trace.cutting_length_mm, program.is_clean());
}
```

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
python -I tools/ci_validate.py
```

## 🧪 Testes

A suite tem 790 testes (`cargo test`, executados em Windows e Linux na CI): 132 de Gerber, 84 de Excellon, 149 de G-code e 60 do crate que partilham, 30 da geometria raster, 103 das formas e da geometria 2D, 115 do CAM puro, 21 do escritor de Gerber e 26 do escritor de Excellon, 35 dos leitores de modelos 3D, 23 do leitor de HP-GL, 9 nos pós-processadores. Um corpus de 21 pequenos ficheiros sintéticos (`tests/golden/`: Gerber em polegadas e milímetros, Excellon com `LZ`/`TZ`, ranhuras e rotas, G-code para GRBL, Marlin e LinuxCNC, com CRLF, Latin-1 e ficheiros danificados) é lido pelos leitores e comparado com um resumo guardado ao lado de cada ficheiro; `EH3D_REGENERATE=1 cargo test` reescreve os resumos para que a alteração se veja no diff, e os mesmos ficheiros são danificados de milhares de maneiras pelo teste de mutação. Verificam que uma camada de cobre típica e um ficheiro métrico típico são lidos por inteiro, as coordenadas omitidas, as duas supressões de zeros, ranhuras, percursos, polegadas para milímetros, cada comando a conhecer a sua linha, arcos por centro e por raio, círculos completos, avanço e movimento modais, somas de verificação Marlin, funções não suportadas comunicadas em vez de adivinhadas, e entradas danificadas: lixo, prefixos cortados e linhas muito longas nunca entram em pânico. A CI executa também `cargo fmt --check`, `cargo clippy` com avisos como erros e `python -I tools/ci_validate.py`. Um segundo corpus de 14 placas (27 ficheiros, `tests/corpus/`) é escrito por um teste nos dialetos do Altium, Allegro, EAGLE e KiCad e para cada função da norma, com um manifesto (origem, licença, SHA-256) e a leitura normalizada de cada ficheiro como snapshot; é a rede de segurança para passar para estes leitores os outros leitores Gerber da suite. A geometria 2D é verificada com oráculos que não usam o seu código (a área de uma união de retângulos contada célula a célula, as identidades entre as quatro operações, a fórmula do raio de um arco), e `tests/field_errors.rs` dos três leitores cobre falhas que outros programas CAM tiveram no terreno.

## 🏗️ Compilação e publicação

A versão vive em `Cargo.toml` (o workspace), em `eh3d.project.json` e, através do workspace, em cada um dos crates; cada versão tem a sua entrada em [CHANGELOG.md](CHANGELOG.md). As versões são publicadas no GitHub; os crates usam-se a partir deste repositório e não estão no crates.io.

## 📂 Estrutura do repositório

<p align="center">
  <img src="images/repository-structure.svg" alt="Estrutura do repositório EH3D-CORE-LIBS" width="100%">
</p>

<details>
<summary>Versão em texto da árvore</summary>

```text
EH3D-CORE-LIBS/
├── crates/
│   ├── eh3d-parser-common/                      o que os três partilham: códigos de aviso, unidades, números e bytes
│   ├── eh3d-parser-gerber/                      leitor Gerber RS-274X
│   ├── eh3d-parser-excellon/                    leitor de ficheiros de furação Excellon
│   ├── eh3d-parser-gcode/                       leitor e intérprete modal de G-code
│   ├── eh3d-parser-hpgl/                        leitor de traçados HP-GL e Bungard
│   ├── eh3d-raster/                             geometria raster
│   ├── eh3d-geometry/                           geometria de uma camada
│   ├── eh3d-cam/                                CAM puro
│   ├── eh3d-writer-gerber/                      escritor de Gerber X2
│   ├── eh3d-writer-excellon/                    escritor de Excellon
│   ├── eh3d-model3d/                            modelos 3D de componentes: VRML 2.0 e STEP com montagens e cores
│   └── eh3d-post/                               percursos e pós-processadores declarativos de G-code
├── docs/                                        READERS.md, o que cada leitor promete e o que não faz, API.md, no que um programa pode confiar, MIGRATION.md, o plano para passar os outros leitores Gerber para este, DIAGNOSTICS.md, os códigos de aviso, e os dados das duas imagens
├── tests/                                       ficheiros de exemplo sintéticos e os seus resumos esperados
├── tools/                                       verificação da CI e do README e ferramentas de imagens
├── images/                                      banner e as imagens de Arquitetura e Estrutura do repositório
├── .github/                                     fluxos de CI e de publicação, modelos de issues e pull requests
├── eh3d.project.json                            manifesto: versão, papel, maturidade e comando de compilação
├── Cargo.toml Cargo.lock                        o workspace e as suas dependências fixadas
├── rust-toolchain.toml                          a toolchain de Rust fixada
├── CHANGELOG.md                                 o que mudou em cada versão
├── AGENTS.md                                    as regras para quem altera o repositório
├── SECURITY.md SUPPORT.md                       como comunicar uma vulnerabilidade e onde perguntar
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   como contribuir, o código de conduta e a licença
```

</details>

## 🗺️ Roteiro e limites conhecidos

**Limites conhecidos hoje**

* Os leitores só foram experimentados com ficheiros de teste, não com uma coleção de ficheiros de produção reais.
* Os ciclos fixos (`G81`..`G89`), e `G41`/`G42` sem tabela de ferramentas, são erros; as correções de comprimento de ferramenta e os ciclos de apalpação são lidos mas o seu efeito na posição não é seguido; `G92`, `G28`/`G30`, `G53` e `G54`..`G59` só são seguidos por `interpret_coordinates` (os outros leitores avisam com `origin-changed` de `G55`..`G59`, `G92.1` e `G92.2`); arcos só no plano XY.
* A compensação de ferramenta (G41, G42) só é seguida por `interpret_compensated`, no plano XY, e só os movimentos vizinhos são verificados entre si; os ciclos fixos além de G81, G82 e G83 não são seguidos.
* Onze programas da suite usam os leitores, e os leitores não tiveram revisão independente.

**A seguir**

* Experimentar os três leitores numa coleção de ficheiros reais e corrigir o que mostrarem.
* Passar os leitores Gerber de PHOENIX-PCB e EH3D-GERBERVIEWER para este, com os snapshots do corpus como rede de segurança (`docs/MIGRATION.md`).
* Fazer o EH3D-DRILLPRO e os programas CAM usar os leitores em vez dos seus.

## 🌍 Idiomas

O README e os textos existem em inglês, espanhol, francês, italiano, alemão, chinês, japonês e português europeu.

## 🔗 Projetos relacionados

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): o contentor de projeto e os tipos de máquina da suite; publicado
* [EH3D-DRILLPRO](https://github.com/JuanenRac/EH3D-DRILLPRO): o programa de furação; hoje tem o seu próprio leitor Excellon
* [EH3D-ISOCAM](https://github.com/JuanenRac/EH3D-ISOCAM): fresagem de isolamento a partir do leitor Gerber
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): simulação do G-code que estes leitores interpretam

## 📚 Documentação

* [O que cada leitor promete](docs/READERS.md): as garantias, os diagnósticos e o que não é feito.
* [A API em que se pode construir](docs/API.md): os dois passos, o público e as promessas.
* [Passar os outros leitores Gerber para este](docs/MIGRATION.md): o plano passo a passo, com os testes de snapshot que têm de passar antes.
* [Um leitor para Gerber e um para Excellon](docs/UNIFICATION.md): o plano para que os leitores deste repositório e os do EH3D-COMMON passem a ser um só, não aplicado: ambos ficam, verificados por testes diferenciais.
* [Registo de alterações](CHANGELOG.md)
* [Âmbito](docs/SCOPE.md): para que serve o programa, o que não fará e o que nunca decide.
* [Requisitos](docs/REQUIREMENTS.md): o registo das capacidades, o estado de cada uma e o teste que a mostra.
* [Estado](docs/STATUS.md): o que existe, o que falta e o que continua em aberto.
* [Ainda não](docs/NOT_YET.md): boas ideias que ficam fora desta versão.
* [Regras para alterar o repositório](AGENTS.md): as regras para quem altera o repositório.

## 🤝 Contribuir e comunidade

* Antes de um pull request execute `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` e `python -I tools/ci_validate.py`: tudo tem de passar. Consulte [CONTRIBUTING.md](CONTRIBUTING.md) e o [código de conduta](CODE_OF_CONDUCT.md).
* O README existe em oito idiomas: uma alteração ao texto faz-se nos oito ficheiros, e as duas imagens são desenhadas a partir de `docs/architecture.json` e `docs/structure.json` com `tools/make_architecture.py` e `tools/make_structure.py`.
* Um leitor nunca deve entrar em pânico nem adivinhar: um caso novo precisa de um teste com entrada danificada, e uma função não suportada é comunicada, não saltada em silêncio.
* Comunique uma vulnerabilidade em privado: [SECURITY.md](SECURITY.md). Perguntas, ideias e relatórios: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENÇA

Software: GPL-3.0-or-later. Ver [LICENSE](LICENSE). Os projetos de hardware da suite usam a CERN OHL-S.
