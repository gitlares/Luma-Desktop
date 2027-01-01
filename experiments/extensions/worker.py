"""One Wasm invocation, no WASI, imports or shared state."""
import resource
import sys
import wasmtime as wasm

resource.setrlimit(resource.RLIMIT_CPU, (1, 1))
config = wasm.Config()
config.consume_fuel = True
config.parallel_compilation = False
engine = wasm.Engine(config)
store = wasm.Store(engine)
store.set_fuel(50_000)
store.set_limits(memory_size=2**21, memories=1, tables=1, table_elements=64, instances=1)
module = wasm.Module(engine, sys.stdin.buffer.read(65536))
exports = wasm.Instance(store, module, []).exports(store)
fn = exports["render"]
signature = fn.type(store)
if signature.params != [wasm.ValType.i32()] or signature.results != [wasm.ValType.i32()]:
    sys.exit(2)
offset = fn(store, int(sys.argv[1]))
memory = exports["memory"]
if offset < 0 or offset >= memory.data_len(store):
    sys.exit(3)
data = memory.read(store, offset, offset + 65)
if 0 not in data:
    sys.exit(4)
sys.stdout.buffer.write(data[:data.index(0)])
