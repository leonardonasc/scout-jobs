import { describe, expect, test } from "bun:test";
import { firstRunSteps, isFirstRun, upcoming } from "./overviewModel";

describe("firstRunSteps", () => {
  test("a fresh install has every step pending", () => {
    const steps = firstRunSteps({
      fullName: "",
      experiences: 0,
      skills: 0,
      activeSources: 0,
      jobs: 0,
    });
    expect(steps.map((step) => step.done)).toEqual([false, false, false]);
    expect(isFirstRun(steps)).toBe(true);
  });

  test("a name alone does not complete the profile", () => {
    const [profile] = firstRunSteps({
      fullName: "Ana",
      experiences: 0,
      skills: 0,
      activeSources: 0,
      jobs: 0,
    });
    expect(profile.done).toBe(false);
  });

  test("done when profile, sources and jobs exist", () => {
    const steps = firstRunSteps({
      fullName: "Ana",
      experiences: 0,
      skills: 3,
      activeSources: 2,
      jobs: 10,
    });
    expect(isFirstRun(steps)).toBe(false);
  });
});

test("upcoming keeps future, active events in order", () => {
  const events = [
    { id: 1, startsAt: 300, cancelledAt: null },
    { id: 2, startsAt: 50, cancelledAt: null },
    { id: 3, startsAt: 200, cancelledAt: 10 },
    { id: 4, startsAt: 150, cancelledAt: null },
  ];
  expect(upcoming(events, 100).map((event) => event.id)).toEqual([4, 1]);
});
