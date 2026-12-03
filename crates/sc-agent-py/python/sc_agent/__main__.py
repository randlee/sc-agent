from pathlib import Path


def main() -> None:
    readme = Path(__file__).resolve().parent / "docs" / "README.md"
    print(f"Installed user docs: {readme}")


if __name__ == "__main__":
    main()
