import { expect, test } from "vitest";
import { createArmedTrigger } from "./arm";

test("first press arms, second press within the window fires", () => {
  let t = 1000;
  const trigger = createArmedTrigger({ now: () => t });
  expect(trigger.isArmed()).toBe(false);
  expect(trigger.press()).toBe("armed");
  expect(trigger.isArmed()).toBe(true);
  t += 1500;
  expect(trigger.remainingMs()).toBe(2500);
  expect(trigger.press()).toBe("fired");
  expect(trigger.isArmed()).toBe(false);
});

test("a press after the window re-arms instead of firing", () => {
  let t = 0;
  const trigger = createArmedTrigger({ now: () => t });
  trigger.press();
  t = 3999;
  expect(trigger.isArmed()).toBe(true);
  t = 4000;
  expect(trigger.isArmed()).toBe(false);
  expect(trigger.press()).toBe("armed");
});

test("disarm cancels", () => {
  const trigger = createArmedTrigger({ now: () => 5, windowMs: 100 });
  trigger.press();
  expect(trigger.remainingMs()).toBe(100);
  trigger.disarm();
  expect(trigger.isArmed()).toBe(false);
  expect(trigger.remainingMs()).toBe(0);
});
