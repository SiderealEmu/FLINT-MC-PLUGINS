"""Draws everything, or the drawings that make some of it."""
import big, far, machines, medium, small

ALL = [small, medium, big, far, machines]


def draw(names=None):
    for m in ALL:
        m.build()
