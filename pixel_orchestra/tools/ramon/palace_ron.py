"""Подмножество RON построек усадьбы для Blender. Игровая проверка — format::parse."""
from ast import literal_eval
import re
from pathlib import Path
from typing import NamedTuple


class Node(NamedTuple):
    name: str
    fields: dict
    args: list
    line: int


def read(path: Path):
    source = path.read_text(encoding="utf8")
    pattern = re.compile(r'//[^\n]*|\s+|[A-Za-z_]\w*|-?\d+|\'[^\']\'|"(?:[^"\\]|\\.)*"|[][():,]|.')
    tokens = [(m.group(),source.count("\n",0,m.start())+1) for m in pattern.finditer(source)
              if not m.group().isspace() and not m.group().startswith("//")]
    tokens.append(("<конец>",source.count("\n")+1))
    pos = 0

    def take(expected=None):
        nonlocal pos
        token,line = tokens[pos]
        if token=="<конец>" or expected and token!=expected:
            raise ValueError(f"{path}:{line}: ожидалось {expected}, получено {token}")
        pos += 1
        return token

    def value():
        token,line = tokens[pos]
        name = ""
        if token[0].isalpha():
            name = take()
            if tokens[pos][0]!="(":
                return name
        elif token not in ("(","["):
            if token.startswith(("'", '"')):
                return literal_eval(take())
            return int(take())
        close = "]" if take()=="[" else ")"
        args,fields = [],{}
        while tokens[pos][0]!=close:
            if tokens[pos+1][0]==":":
                field = take()
                take(":")
                if field in fields:
                    raise ValueError(f"{path}:{line}: повтор поля {field}")
                fields[field] = value()
            else:
                args.append(value())
            if tokens[pos][0]!=close:
                take(",")
        take(close)
        if fields and args:
            raise ValueError(f"{path}:{line}: смешаны аргументы и поля")
        if name or fields:
            return Node(name,fields,args,line)
        return args if close=="]" else tuple(args)

    document = value()
    if pos!=len(tokens)-1 or document.fields["body"].name not in ("Parts", "House"):
        raise ValueError(f"{path}: ожидается body: Parts или House")
    return document.fields
