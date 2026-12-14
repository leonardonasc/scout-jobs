// Carta de apresentação ou resposta: texto simples, uma coluna.
// Todo o conteúdo vem de /data.json (strings nunca são interpretadas).
#let d = json("/data.json")
#set document(title: d.name, author: d.name)
#set page(paper: "a4", margin: (x: 2.2cm, y: 2cm))
#set text(font: "Libertinus Serif", size: 11pt, lang: d.language)
#set par(leading: 0.62em, spacing: 1em, justify: false)
#show link: set text(fill: rgb("#1d4ed8"))

#text(size: 1.45em, weight: "bold", d.name)
#if d.contact.len() > 0 [ \ #text(fill: rgb("#52525b"), d.contact.join("  |  "))]
#v(1.2em)

#for p in d.paragraphs [
  #for (i, line) in p.split("\n").enumerate() [#if i > 0 [ \ ]#line]

]
