import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { DataTable, type ColumnDef } from "./DataTable";

afterEach(() => {
  cleanup();
});

interface Item {
  id: string;
  name: string;
  qty: number;
}

const COLUMNS: ColumnDef<Item>[] = [
  {
    key: "name",
    header: "Name",
    sortValue: (r) => r.name,
    render: (r) => r.name,
  },
  {
    key: "qty",
    header: "Qty",
    align: "right",
    sortValue: (r) => r.qty,
    render: (r) => r.qty,
  },
];

describe("DataTable", () => {
  it("renders rows, paginates, and sorts cleanly", () => {
    const rows: Item[] = [
      { id: "1", name: "Panadol", qty: 50 },
      { id: "2", name: "Augmentin", qty: 12 },
      { id: "3", name: "Brufen", qty: 30 },
    ];
    render(
      <DataTable
        rows={rows}
        columns={COLUMNS}
        rowKey={(r) => r.id}
        pageSize={2}
      />
    );

    expect(screen.getByText("Panadol")).toBeInTheDocument();
    expect(screen.getByText("Augmentin")).toBeInTheDocument();
    expect(screen.queryByText("Brufen")).not.toBeInTheDocument();

    fireEvent.click(screen.getByLabelText("Next page"));
    expect(screen.getByText("Brufen")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Name"));
    expect(screen.getByText("Augmentin")).toBeInTheDocument();
  });
});
