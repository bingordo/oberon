Small checked Oberon frontend library for the separate Rust native compiler. Uses `syntax` and `sema` only; no code-generation crate dependencies.

Supported procedure subset: value `INTEGER` parameters, scalar `INTEGER` locals/globals, fixed one-dimensional `ARRAY n OF INTEGER` declarations with literal nonzero lengths up to 1024, private named or anonymous INTEGER-only record variables, assignments, field and array access, IF/ELSIF, WHILE, integer-returning procedures, same-module calls and module BEGIN initialization. Unsupported constructs fail closed.

Private INTEGER-only records are projected to **one contiguous, zeroed, addressable memory object per record**, using the checked fixed INTEGER-array storage representation with field indices resolved from source field names (four-byte elements, with checked byte extent and storage length). Direct `r.field` reads and writes and direct `a := b` whole-record copies now use that same object. This is a **restricted homogeneous layout**, not a general record ABI: exported types and objects, heterogeneous fields, record-valued parameters and returns, pointers, aggregate address exposure, record-valued VAR arguments and external record references are unsupported. The semantic checker remains authoritative for source types and assignment compatibility; a rejected shape never receives invented layout.

The projection exports arrays through `Function.arrays: Vec<ArrayLocal>`, with `ArrayLocal { name, length }`, `Expr::ArrayElement` and `Stmt::AssignArray`. Array indices are semantic-checked expressions. The consuming compiler owns frame layout, zero initialization, signed bounds traps, SSA and machine code. The bridge does not expose array ABI parameters, open/multidimensional arrays or module imports.

Checked `VAR INTEGER` calls may also take scalar INTEGER record-leaf designators,
including nested private-record leaves and aligned INTEGER fields in mixed
BYTE/INTEGER record storage. Homogeneous records reuse the existing checked
word-array element address; mixed records carry the authoritative byte offset
as `AddressOfRecordField`. This exposes only the selected checked scalar
leaf, not a record ABI, arbitrary address escape, a BYTE reference or
pointer-dereference argument. Imported and local scalar calls share the same
address admission rules.

The native compiler pins this repository to a reviewed commit; changes to the bridge require updating that pinned Git revision and running focused driver and compiler-ci source/native GAS/direct ELF execution tests. Until then, the change is only a frontend candidate and is not available to the production `bingordo/compiler` driver.

The limited homogeneous record representation also retains **declared record extension** within the module: the fields of an `Extended = RECORD (Base) ... END` record begin with the base fields at the same offsets. A source-checked assignment `base := extended` copies only the base prefix; `extended := base` remains a semantic error. This is not runtime type information, a general polymorphic record ABI, or a substitute for pointer/VAR record-parameter support.

O2c nested homogeneous records: a checked record field can itself be a private INTEGER-only record, named or inline. Leaf fields are laid out depth-first in one contiguous allocation, using dot-delimited *internal* field paths (Oberon source identifiers cannot contain dots). Checked designators such as `outer.inner.count` resolve to a constant word offset. The projection still rejects arrays embedded in records, heterogeneous leaf types, pointer fields, exported record layout, and first-class aggregate-valued expressions or parameters; it does not introduce pointers or ABI promises.

Selected homogeneous subrecords now support direct source-checked assignment, e.g. `a.left := b.right` and `a.left := pair`. The frontend resolves each selected subrecord's contiguous leaf-word region, validates matching relative paths (including legal derived-to-base prefixes), and copies each word through the same checked array-memory operations. When source and destination share a root allocation, the word order follows memmove direction to prevent overlapping forward copies from corrupting later inputs. General address escape, arbitrary aggregate expressions and exported record ABI remain out of scope.

O2c fail-closed source distinction: Oberon accepts inherited record fields that are hidden by a same-named derived field (with a warning). The current compact leaf-path projection cannot identify both declarations separately. Such derived record layouts are rejected rather than lowering a field selection to the wrong inherited offset. This restriction can be removed after the TypeId aggregate representation preserves checked declaration identities.
