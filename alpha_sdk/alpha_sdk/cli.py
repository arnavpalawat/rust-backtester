"""CLI entry point: alpha compile strategies/my_strat.py -o my_strat.alpha"""

import argparse
import importlib.util
import json
import sys


def main():
    parser = argparse.ArgumentParser(prog="alpha", description="Alpha SDK CLI")
    sub = parser.add_subparsers(dest="cmd")

    compile_p = sub.add_parser("compile", help="Compile a Python strategy to .alpha")
    compile_p.add_argument("source", help="Path to .py file containing @alpha strategies")
    compile_p.add_argument("-o", "--output", help="Output .alpha file path")

    validate_p = sub.add_parser("validate", help="Validate a .alpha file")
    validate_p.add_argument("alpha_file", help="Path to .alpha file")

    args = parser.parse_args()

    if args.cmd == "compile":
        compile_strategy(args.source, args.output)
    elif args.cmd == "validate":
        validate_alpha(args.alpha_file)
    else:
        parser.print_help()


def compile_strategy(source: str, output: str | None):
    spec = importlib.util.spec_from_file_location("strat", source)
    if spec is None or spec.loader is None:
        print(f"Error: cannot load {source}", file=sys.stderr)
        sys.exit(1)

    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)

    found = 0
    for name in dir(mod):
        obj = getattr(mod, name)
        if hasattr(obj, "_alpha_compiled"):
            compiled = obj._alpha_compiled
            out_path = output or f"{compiled['metadata']['name']}.alpha"
            with open(out_path, "w") as f:
                json.dump(compiled, f, indent=2)
            print(f"Compiled {compiled['metadata']['name']} -> {out_path}")
            found += 1

    if found == 0:
        print("Error: no @alpha-decorated functions found", file=sys.stderr)
        sys.exit(1)


def validate_alpha(path: str):
    with open(path) as f:
        data = json.load(f)

    errors = []

    if "alpha_version" not in data:
        errors.append("missing 'alpha_version'")
    if "metadata" not in data:
        errors.append("missing 'metadata'")
    if "signals" not in data:
        errors.append("missing 'signals'")

    # Check indicator refs in signals point to declared indicators
    declared_indicators = set(data.get("indicators", {}).keys())
    declared_params = set(data.get("params", {}).keys())
    declared_state = set(data.get("state_vars", {}).keys())

    def check_expr(expr: dict, path: str):
        t = expr.get("type")
        if t == "IndicatorRef" and expr.get("name") not in declared_indicators:
            errors.append(f"{path}: unknown indicator '{expr['name']}'")
        elif t == "Param" and expr.get("name") not in declared_params:
            errors.append(f"{path}: unknown param '{expr['name']}'")
        elif t == "StateVar" and expr.get("name") not in declared_state:
            errors.append(f"{path}: unknown state var '{expr['name']}'")
        # Recurse
        for key in ("left", "right", "operand", "cond", "then_expr", "else_expr", "expr"):
            if key in expr and isinstance(expr[key], dict):
                check_expr(expr[key], f"{path}.{key}")
        for key in ("values", "args"):
            if key in expr and isinstance(expr[key], list):
                for i, v in enumerate(expr[key]):
                    if isinstance(v, dict):
                        check_expr(v, f"{path}.{key}[{i}]")

    for sig_name, sig in data.get("signals", {}).items():
        check_expr(sig["condition"], f"signals.{sig_name}.condition")

    if errors:
        print(f"Validation FAILED ({len(errors)} errors):")
        for e in errors:
            print(f"  - {e}")
        sys.exit(1)
    else:
        print(f"Valid: {path}")


if __name__ == "__main__":
    main()
