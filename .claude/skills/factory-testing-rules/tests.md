<!-- Copied from mattpocock/skills (MIT, Copyright (c) 2026 Matt Pocock), skills/engineering/tdd at 6f7f783. -->

# Good and Bad Tests

## Good Tests

**Integration-style**: Test through real interfaces, not mocks of internal parts.

```typescript
// GOOD: Tests observable behavior
test("user can checkout with valid cart", async () => {
  const cart = createCart();
  cart.add(product);
  const result = await checkout(cart, paymentMethod);
  expect(result.status).toBe("confirmed");
});
```

Characteristics:

- Tests behavior users/callers care about
- Uses public API only
- Survives internal refactors
- Describes WHAT, not HOW
- One logical assertion per test

## Bad Tests

**Implementation-detail tests**: Coupled to internal structure.

```typescript
// BAD: Tests implementation details
test("checkout calls paymentService.process", async () => {
  const mockPayment = jest.mock(paymentService);
  await checkout(cart, payment);
  expect(mockPayment.process).toHaveBeenCalledWith(cart.total);
});
```

Red flags:

- Mocking internal collaborators
- Testing private methods
- Asserting on call counts/order
- Test breaks when refactoring without behavior change
- Test name describes HOW not WHAT
- Verifying through external means instead of interface

```typescript
// BAD: Bypasses interface to verify
test("createUser saves to database", async () => {
  await createUser({ name: "Alice" });
  const row = await db.query("SELECT * FROM users WHERE name = ?", ["Alice"]);
  expect(row).toBeDefined();
});

// GOOD: Verifies through interface
test("createUser makes user retrievable", async () => {
  const user = await createUser({ name: "Alice" });
  const retrieved = await getUser(user.id);
  expect(retrieved.name).toBe("Alice");
});
```

**Tautological tests**: Expected value restates the implementation, so the test passes by construction.

```typescript
// BAD: Expected value is recomputed the way the code computes it
test("calculateTotal sums line items", () => {
  const items = [{ price: 10 }, { price: 5 }];
  const expected = items.reduce((sum, i) => sum + i.price, 0);
  expect(calculateTotal(items)).toBe(expected);
});

// GOOD: Expected value is an independent, known literal
test("calculateTotal sums line items", () => {
  expect(calculateTotal([{ price: 10 }, { price: 5 }])).toBe(15);
});
```

<!-- The two examples below are the factory's own, not from mattpocock/skills. -->

**Dependent tests**: A test relies on data another test left behind, so it fails run alone or in another order.

```typescript
// BAD: The second test needs the record the first one saved
test("saves a user", async () => {
  await store.save({ id: "u1", name: "Alice" });
});
test("finds a saved user", async () => {
  expect((await store.find("u1")).name).toBe("Alice");
});

// GOOD: Each test prepares its own data in its own store
test("finds a saved user", async () => {
  const store = createStore(freshTempFile());
  await store.save({ id: "u1", name: "Alice" });
  expect((await store.find("u1")).name).toBe("Alice");
});
```

**Latest-entry tests**: A test about one entry of a growing record reads whichever entry is newest, so the next entry breaks it.

```typescript
// BAD: Takes the topmost changelog section as the 2.0.0 one
test("the 2.0.0 entry lists the fix", () => {
  const sections = readChangelog().split(/^## /m).slice(1);
  expect(sections[0]).toContain("Fixed");
});

// GOOD: Finds the entry by its version
test("the 2.0.0 entry lists the fix", () => {
  const section = readChangelog().split(/^## /m).find((s) => s.startsWith("2.0.0"));
  expect(section).toContain("Fixed");
});
```
