"""Read a successful Classic ai.train command for a single producer."""


def accepted(n, batch):
    """The engine reports queue growth in n and requested batch size in b."""
    made = int(n)
    if not 0 < made <= int(batch) <= 5:
        raise ValueError("invalid training receipt for a single producer")
    return made
