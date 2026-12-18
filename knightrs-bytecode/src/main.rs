mod cli;

use cli::CliOpts;
use knightrs_bytecode::env::Environment;
use knightrs_bytecode::gc::Gc;
use knightrs_bytecode::parser::Parser;
use knightrs_bytecode::span::ProgramSource;
use knightrs_bytecode::vm::Vm;

fn run(
	env: &mut Environment<'_>,
	source: ProgramSource<'_>,
	program: &str,
	argv: impl Iterator<Item = String>,
) -> Result<(), String> {
	let gc = env.gc();
	let parser = Parser::new(env, source, program).map_err(|s| s.to_string())?;

	gc._pause();
	let program = parser.parse_program().map_err(|err| err.to_string())?;

	// dbg!(&program);

	let mut vm = Vm::new(&program, env);
	// gc.add_mark_fn(|| vm.mark());
	gc._unpause();

	vm.run_entire_program(argv).map_err(|e| e.to_string()).and(Ok(()))
}

fn main() {
	let cliopts = CliOpts::from_argv();

	let gc = Gc::default();
	gc.execute(|gc| {
		let mut env = Environment::new(
			cliopts.options().clone(), // TODO: remove this clone
			gc,
		);

		// TODO: args
		for maybe_oops in cliopts.source_iter() {
			if let Err(err) = maybe_oops.map_err(|x| x.to_string()).and_then(|(program, source)| {
				run(&mut env, source, &program, cliopts.argv()).map_err(|s| s.clone())
			}) {
				eprintln!("error: {err}");
				std::process::exit(1);
			}
		}
	});
}
