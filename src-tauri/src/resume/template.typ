// Modelo ATS de uma coluna: títulos convencionais, sem tabelas nem ícones.
// Todo o conteúdo vem de /data.json (strings nunca são interpretadas).
#let d = json("/data.json")
#let l = d.labels
#set document(title: d.name, author: d.name)
#set page(paper: "a4", margin: (x: 1.6cm, y: 1.3cm))
#set text(font: "Libertinus Serif", size: d.fontSize * 1pt, lang: d.language)
#set par(leading: 0.5em, spacing: 0.55em, justify: false)
#set list(indent: 0.4em, body-indent: 0.45em, spacing: 0.4em)
#show link: set text(fill: rgb("#1d4ed8"))
#show heading.where(level: 2): it => block(above: 0.95em, below: 0.45em, width: 100%)[
  #text(size: 1.05em, weight: "bold", upper(it.body))
  #v(-0.55em)
  #line(length: 100%, stroke: 0.5pt + rgb("#71717a"))
]

#align(center)[
  #text(size: 1.75em, weight: "bold", d.name)
  #if d.title != "" [ \ #text(size: 1.1em, d.title)]
  #let items = d.contact.map(c => [#c]) + d.links.map(x => link(x.url, x.label))
  #if items.len() > 0 [ \ #items.join([ #h(0.3em)|#h(0.3em) ])]
]

#if d.summary != "" [
  == #l.summary
  #d.summary
]

#if d.skills.len() > 0 [
  == #l.skills
  #d.skills.join(" · ")
]

#if d.experiences.len() > 0 [
  == #l.experience
  #for e in d.experiences [
    #block(above: 0.7em, below: 0.35em)[
      *#e.role* — #e.company#if e.location != none [, #e.location] #h(1fr) #e.period
    ]
    #for h in e.highlights [- #h
    ]
  ]
]

#if d.projects.len() > 0 [
  == #l.projects
  #for p in d.projects [
    #block(above: 0.6em, below: 0.3em)[
      *#p.name*#if p.url != none [ — #link(p.url, p.url)]#if p.stacks.len() > 0 [ #h(1fr) #emph(p.stacks.join(", "))]
    ]
    #if p.description != "" [#p.description]
  ]
]

#if d.educations.len() > 0 [
  == #l.education
  #for x in d.educations [- #x
  ]
]

#if d.certifications.len() > 0 [
  == #l.certifications
  #for x in d.certifications [- #x
  ]
]

#if d.languages.len() > 0 [
  == #l.languages
  #d.languages.join(" · ")
]
