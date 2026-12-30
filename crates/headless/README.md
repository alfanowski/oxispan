# oxispan-headless

A renderer without a screen. It keeps the tree a native renderer would keep, prints it, and
refuses any batch that breaks the protocol.

The tests run on it, and it is the reference for whoever writes a renderer: given the same
batches, the two trees must be equal.
