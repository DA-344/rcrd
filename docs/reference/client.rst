Client
======

.. currentmodule:: rcrd

.. autoclass:: rcrd.Client
   :inherited-members:

.. autofunction:: rcrd.default_intents

Listeners without a client
--------------------------

.. autofunction:: rcrd.event

.. autofunction:: rcrd.listen

.. autoclass:: rcrd.EventListener

Bundles
-------

.. autoclass:: rcrd.Bundle

Connection
----------

.. autoclass:: rcrd.GatewayClient

.. autoclass:: rcrd.Http

Missing values
--------------

.. py:data:: UNSET
   :type: Unset

   The default of parameters that are not changed if they are left out. See :ref:`changing-values`.

.. autoclass:: rcrd.Unset

Version
-------

.. py:data:: __version__
   :type: str

   The version of the library, such as ``"0.1.0"``.

.. py:data:: version_info

   The version as a named tuple with the fields ``major``, ``minor``, ``micro``, ``releaselevel``
   and ``serial``, like :data:`sys.version_info`. Use it to compare versions:

   .. code-block:: python3

       if rcrd.version_info >= (0, 2):
           ...
