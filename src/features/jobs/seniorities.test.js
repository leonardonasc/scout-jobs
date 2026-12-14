import { describe, expect, test } from "bun:test";
import { matchesSeniorityFilter, toggleSeniority } from "./seniorities.ts";

describe("seniority multiselect", () => {
  test("selects multiple values and removes a single value", () => {
    const selected = toggleSeniority(toggleSeniority([], "junior"), "senior");
    expect(selected).toEqual(["junior", "senior"]);
    expect(toggleSeniority(selected, "junior")).toEqual(["senior"]);
  });

  test("empty selection means all, and unknown is selectable", () => {
    expect(matchesSeniorityFilter("mid", [])).toBe(true);
    expect(matchesSeniorityFilter(null, ["unknown"])).toBe(true);
    expect(matchesSeniorityFilter("junior", ["junior", "senior"])).toBe(true);
    expect(matchesSeniorityFilter("mid", ["junior", "senior"])).toBe(false);
  });
});
