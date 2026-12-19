"""Adversarial inputs shared by authoring and frame-request tests."""


class Cursor(list):
    """A list whose iterator starts where the last request stopped."""

    position = 0

    def __iter__(self):
        return self

    def __next__(self):
        if self.position == len(self):
            raise StopIteration
        self.position += 1
        return self[self.position - 1]


class Short(list):
    def __len__(self):
        return super().__len__() + 1


class Replay(list):
    """Fail if a single call asks the original object for its count or items twice."""

    counted = False
    read = False

    def __len__(self):
        if self.counted:
            raise AssertionError("counted the input twice")
        self.counted = True
        return super().__len__()

    def __iter__(self):
        if self.read:
            raise AssertionError("iterated the input twice")
        self.read = True
        return super().__iter__()
