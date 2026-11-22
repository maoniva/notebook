export async function pause(milliseconds: number): Promise<void> {
  await new Promise((resolve) => {
    setTimeout(resolve, milliseconds);
  });
}

export async function until(check: () => Promise<boolean>, timeout = 10_000): Promise<void> {
  const deadline = Date.now() + timeout;

  while (!(await check())) {
    if (Date.now() > deadline) {
      throw new Error("the condition never held");
    }

    await pause(50);
  }
}
