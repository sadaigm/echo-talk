"""EchoTalk — push-to-talk dictation client.

Posts recorded WAV audio to a whisper.cpp /inference endpoint, optionally polishes the
transcript with a local ollama model, and pastes the result at the cursor.
"""

__version__ = "0.1.0"
