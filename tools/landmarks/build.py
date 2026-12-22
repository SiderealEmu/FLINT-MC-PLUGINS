"""Draws everything, or the drawings that make some of it."""
import big, far, medium, small

ALL = [small, medium, big, far]


def draw(names=None):
    for m in ALL:
        m.build()
