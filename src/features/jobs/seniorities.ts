export const SENIORITY_OPTIONS = [
  { value: "internship", label: "Estágio" },
  { value: "trainee", label: "Trainee" },
  { value: "junior", label: "Júnior" },
  { value: "mid", label: "Pleno" },
  { value: "senior", label: "Sênior" },
  { value: "lead", label: "Liderança" },
  { value: "unknown", label: "Não informada" },
] as const;

export function toggleSeniority(selected: string[], value: string) {
  return selected.includes(value)
    ? selected.filter((item) => item !== value)
    : [...selected, value];
}

export function matchesSeniorityFilter(
  seniority: string | null,
  selected: string[],
) {
  return selected.length === 0 || selected.includes(seniority ?? "unknown");
}
